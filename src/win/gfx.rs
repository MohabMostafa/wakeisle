//! Direct2D and DirectWrite behind the Canvas trait.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::ManuallyDrop;
use std::rc::Rc;

use windows::core::{Interface, Result, BOOL, HSTRING};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows_numerics::{Matrix3x2, Vector2};

use crate::canvas::{Align, Canvas, Color, Face, Font, Sheet, CAP, WHITE};
use crate::pulse::{self, Step};
use crate::savers::GLYPHS;
use crate::{info, warn};

/// Lines are laid out in a box this wide, so ink can be measured from its edges.
const BOX: f32 = 8192.0;

pub struct Gfx {
    d2d: ID2D1Factory,
    dw: IDWriteFactory,
    faces: [HSTRING; 3],
    fonts: Option<IDWriteFontCollection>,
    /// Chosen fonts by name. Face::Named holds the position. None: not installed.
    named: RefCell<Vec<(String, Option<HSTRING>)>>,
    families: OnceCell<Vec<String>>,
    rain: HSTRING,
    round: ID2D1StrokeStyle,
}

impl Gfx {
    pub fn new() -> Result<Rc<Gfx>> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            dw.GetSystemFontCollection(&mut fonts, false)?;
            let first = |names: &[&str]| {
                for n in names {
                    let (mut i, mut found) = (0, BOOL(0));
                    if let Some(f) = &fonts {
                        let _ = f.FindFamilyName(&HSTRING::from(*n), &mut i, &mut found);
                    }
                    if found.as_bool() {
                        return HSTRING::from(*n);
                    }
                }
                warn!("gfx", "none of these fonts is installed: {names:?}");
                HSTRING::from(names[names.len() - 1])
            };
            let faces = [first(&["Segoe UI Variable Text", "Segoe UI"]), first(&["Segoe UI Variable Display", "Segoe UI"]), first(&["Cascadia Mono", "Consolas"])];
            let rain = first(&["MS Gothic", "Yu Gothic UI", "Consolas"]);
            info!("gfx", "fonts: {faces:?}, {rain:?}");
            let round = d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    ..Default::default()
                },
                None,
            )?;
            Ok(Rc::new(Gfx { d2d, dw, faces, fonts, named: RefCell::default(), families: OnceCell::new(), rain, round }))
        }
    }

    fn family(&self, name: &str) -> Option<Face> {
        if name.is_empty() {
            return None;
        }
        let mut all = self.named.borrow_mut();
        let i = all.iter().position(|f| f.0 == name).unwrap_or_else(|| {
            let (mut i, mut found) = (0, BOOL(0));
            if let Some(f) = &self.fonts {
                let _ = unsafe { f.FindFamilyName(&HSTRING::from(name), &mut i, &mut found) };
            }
            if !found.as_bool() {
                warn!("gfx", "a chosen font is not installed, using the standard one");
            }
            all.push((name.into(), found.as_bool().then(|| HSTRING::from(name))));
            all.len() - 1
        });
        all[i].1.as_ref().map(|_| Face::Named(i as u16))
    }

    fn face(&self, f: Face) -> HSTRING {
        match f {
            Face::Named(i) => self.named.borrow().get(i as usize).and_then(|f| f.1.clone()).unwrap_or_else(|| self.faces[0].clone()),
            Face::Text => self.faces[0].clone(),
            Face::Display => self.faces[1].clone(),
            Face::Mono => self.faces[2].clone(),
        }
    }

    /// Names of all fonts with letters. Symbol fonts would turn every word into pictures.
    fn list(&self) -> Vec<String> {
        let Some(fonts) = &self.fonts else { return vec![] };
        let read = |i: u32| -> Result<Option<String>> {
            unsafe {
                let f = fonts.GetFontFamily(i)?;
                let font = f.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)?;
                if font.IsSymbolFont().as_bool() || !font.HasCharacter('a' as u32)?.as_bool() || !font.HasCharacter('0' as u32)?.as_bool() {
                    return Ok(None);
                }
                let names = f.GetFamilyNames()?;
                let (mut at, mut found) = (0, BOOL(0));
                names.FindLocaleName(windows::core::w!("en-us"), &mut at, &mut found)?;
                let at = if found.as_bool() { at } else { 0 };
                let mut b = vec![0u16; names.GetStringLength(at)? as usize + 1];
                names.GetString(at, &mut b)?;
                Ok(Some(String::from_utf16_lossy(&b[..b.len() - 1])))
            }
        };
        let mut v: Vec<String> = (0..unsafe { fonts.GetFontFamilyCount() }).filter_map(|i| read(i).ok().flatten()).collect();
        v.sort_by_key(|n| n.to_lowercase());
        v.dedup();
        info!("gfx", "{} fonts to choose from", v.len());
        v
    }

    fn target_props(kind: D2D1_RENDER_TARGET_TYPE, alpha: D2D1_ALPHA_MODE) -> D2D1_RENDER_TARGET_PROPERTIES {
        D2D1_RENDER_TARGET_PROPERTIES {
            r#type: kind,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        }
    }

    fn format(&self, family: &HSTRING, size: f32, weight: u16) -> Result<IDWriteTextFormat> {
        unsafe {
            let f = self.dw.CreateTextFormat(
                family,
                None,
                DWRITE_FONT_WEIGHT(weight as i32),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size.max(1.0),
                windows::core::w!("en-US"),
            )?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(f)
        }
    }

    fn lay(&self, s: &str, family: &HSTRING, size: f32, weight: u16) -> Result<Laid> {
        unsafe {
            let wide: Vec<u16> = s.encode_utf16().collect();
            let layout = self.dw.CreateTextLayout(&wide, &self.format(family, size, weight)?, BOX, 512.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            let mut lines = [DWRITE_LINE_METRICS::default(); 1];
            let mut n = 0;
            layout.GetLineMetrics(Some(&mut lines), &mut n)?;
            let o = layout.GetOverhangMetrics()?;
            Ok(Laid { width: m.widthIncludingTrailingWhitespace, left: m.left, baseline: lines[0].baseline, ink: (-o.left, BOX + o.right), layout })
        }
    }
}

struct Laid {
    layout: IDWriteTextLayout,
    width: f32,
    left: f32,
    baseline: f32,
    /// Leftmost and rightmost visible pixels.
    ink: (f32, f32),
}

/// A block of memory pixels that both Direct2D and layered windows understand.
pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
}

impl Surface {
    pub fn new(w: i32, h: i32) -> Result<Surface> {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bmp.into());
            Ok(Surface { dc, bmp, old, bits: bits.cast(), w, h })
        }
    }
    pub fn pixels(&mut self) -> &mut [u32] {
        // Direct2D has finished with the memory: EndDraw ran and the DC was flushed.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize)
        }
    }
    /// Reuses this surface when it is big enough and not wastefully large.
    pub fn fit(slot: &mut Option<Surface>, w: i32, h: i32) -> Result<&mut Surface> {
        let ok = slot.as_ref().is_some_and(|s| s.w >= w && s.h >= h && s.w as i64 * s.h as i64 <= 6 * (w as i64 * h as i64).max(40_000));
        if !ok {
            *slot = None;
            // Room to grow keeps a spring from allocating every frame.
            *slot = Some(Surface::new((w * 5 / 4 + 63) & !63, (h * 5 / 4 + 63) & !63)?);
        }
        Ok(slot.as_mut().unwrap())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Draws into a Surface on the CPU. Used for the island, which needs no graphics card at all.
pub struct Soft {
    pub pen: Pen,
    target: ID2D1DCRenderTarget,
}

impl Soft {
    pub fn new(g: &Rc<Gfx>) -> Result<Soft> {
        unsafe {
            let target = g.d2d.CreateDCRenderTarget(&Gfx::target_props(D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ALPHA_MODE_PREMULTIPLIED))?;
            Ok(Soft { pen: Pen::new(g.clone(), target.cast()?)?, target })
        }
    }
    pub fn paint(&mut self, s: &Surface, w: i32, h: i32, view: Eyepiece, draw: impl FnOnce(&mut Pen)) -> Result<()> {
        unsafe {
            self.target.BindDC(s.dc, &RECT { left: 0, top: 0, right: w, bottom: h })?;
        }
        self.pen.paint(view, None, draw)
    }
}

/// Draws straight to a window with the graphics card. Used for full-screen screensavers.
pub struct Hard {
    pub pen: Pen,
}

impl Hard {
    pub fn new(g: &Rc<Gfx>, hwnd: HWND, w: u32, h: u32) -> Result<Hard> {
        unsafe {
            let win = D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd, pixelSize: D2D_SIZE_U { width: w, height: h }, presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY };
            let t = g.d2d.CreateHwndRenderTarget(&Gfx::target_props(D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_ALPHA_MODE_IGNORE), &win)?;
            Ok(Hard { pen: Pen::new(g.clone(), t.cast()?)? })
        }
    }
}

/// Where drawing starts and how big one unit is, in pixels.
#[derive(Clone, Copy)]
pub struct Eyepiece {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Clip {
    None,
    Layer,
    Box,
}

#[derive(Clone, Copy)]
struct Level {
    s: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: f32,
    clip: Clip,
}

struct Rain {
    sheet: Sheet,
    scale: f32,
    bmp: ID2D1Bitmap,
    tile: f32,
}

pub struct Pen {
    g: Rc<Gfx>,
    rt: ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    cur: Level,
    stack: Vec<Level>,
    base: f32,
    laid: HashMap<u64, Laid>,
    rain: Vec<Rain>,
    pictures: Vec<(usize, usize, ID2D1Bitmap)>,
    /// The font that stands in for Face::Text, and how much smaller it is drawn so that labels
    /// in a wide font still fit.
    text: (String, Option<Face>, f32),
}

fn color(c: Color, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.0, g: c.1, b: c.2, a }
}
fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}
fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}
fn bitmap_props() -> D2D1_BITMAP_PROPERTIES {
    D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 }
}

impl Pen {
    fn new(g: Rc<Gfx>, rt: ID2D1RenderTarget) -> Result<Pen> {
        unsafe {
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = rt.CreateSolidColorBrush(&color(WHITE, 1.0), None)?;
            let cur = Level { s: 1.0, x: 0.0, y: 0.0, w: 0.0, h: 0.0, alpha: 1.0, clip: Clip::None };
            Ok(Pen { g, rt, brush, cur, stack: vec![], base: 1.0, laid: HashMap::new(), rain: vec![], pictures: vec![], text: Default::default() })
        }
    }

    pub fn paint(&mut self, e: Eyepiece, back: Option<Color>, draw: impl FnOnce(&mut Pen)) -> Result<()> {
        unsafe {
            self.rt.BeginDraw();
            self.rt.SetTransform(&Matrix3x2::identity());
            let c = back.map_or(D2D1_COLOR_F::default(), |c| color(c, 1.0));
            self.rt.Clear(Some(&c));
            self.base = e.scale;
            self.cur = Level { s: e.scale, x: e.x, y: e.y, w: e.w, h: e.h, alpha: 1.0, clip: Clip::None };
            self.stack.clear();
            self.aim();
            pulse::at(Step::Scene);
            draw(self);
            while !self.stack.is_empty() {
                self.pop();
            }
            pulse::at(Step::Present);
            self.rt.EndDraw(None, None)
        }
    }

    fn aim(&self) {
        let c = &self.cur;
        unsafe { self.rt.SetTransform(&Matrix3x2 { m11: c.s, m12: 0.0, m21: 0.0, m22: c.s, m31: c.x, m32: c.y }) }
    }

    fn ink(&self, c: Color, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&color(c, (a * self.cur.alpha).clamp(0.0, 1.0))) };
        &self.brush
    }

    fn clip_to(&self, shape: Option<ID2D1Geometry>, bounds: D2D_RECT_F) {
        let mut p = D2D1_LAYER_PARAMETERS {
            contentBounds: bounds,
            geometricMask: ManuallyDrop::new(shape),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe {
            self.rt.PushLayer(&p, None);
            ManuallyDrop::drop(&mut p.geometricMask);
        }
    }

    fn laid(&mut self, s: &str, mut f: Font) -> Option<&Laid> {
        if let (Face::Text, Some(face)) = (f.face, self.text.1) {
            f.face = face;
            f.size *= self.text.2;
        }
        let mut h = DefaultHasher::new();
        (s, f.face, f.size.to_bits(), f.weight).hash(&mut h);
        let key = h.finish();
        if !self.laid.contains_key(&key) {
            if self.laid.len() > 900 {
                self.laid.clear();
            }
            match self.g.lay(s, &self.g.face(f.face), f.size, f.weight) {
                Ok(l) => {
                    self.laid.insert(key, l);
                }
                Err(e) => {
                    warn!("gfx", "text layout failed: {e}");
                    return None;
                }
            }
        }
        self.laid.get(&key)
    }

    fn put(&mut self, s: &str, f: Font, x: impl Fn(&Laid) -> f32, base: f32, c: Color, a: f32) {
        if s.is_empty() || a * self.cur.alpha <= 0.003 {
            return;
        }
        let Some(l) = self.laid(s, f) else { return };
        let (at, layout) = (v(x(l), base - l.baseline), l.layout.clone());
        unsafe { self.rt.DrawTextLayout(at, &layout, self.ink(c, a), D2D1_DRAW_TEXT_OPTIONS_NONE) };
    }

    /// Path of the eyelids: a lens when open, one drooping line when shut.
    fn lids(&self, open: f32) -> Result<ID2D1PathGeometry> {
        unsafe {
            let g = self.g.d2d.CreatePathGeometry()?;
            let k = g.Open()?;
            k.BeginFigure(v(-10.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
            k.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(0.0, 5.5 - 16.0 * open), point2: v(10.0, 0.0) });
            k.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(0.0, 5.5 + 5.0 * open), point2: v(-10.0, 0.0) });
            k.EndFigure(D2D1_FIGURE_END_CLOSED);
            k.Close()?;
            Ok(g)
        }
    }

    fn sheet(&mut self, s: Sheet) -> Option<usize> {
        if let Some(i) = self.rain.iter().position(|r| r.sheet == s && r.scale == self.base) {
            return Some(i);
        }
        // One for a full screen or preview and one for the thumbnail is all that is ever in use.
        if self.rain.len() > 2 {
            self.rain.remove(0);
        }
        match self.make_sheet(s) {
            Ok(r) => self.rain.push(r),
            Err(e) => {
                warn!("gfx", "glyph sheet failed: {e}");
                return None;
            }
        }
        Some(self.rain.len() - 1)
    }

    /// Pre-renders every rain glyph in three styles: plain, glowing and leading.
    fn make_sheet(&self, s: Sheet) -> Result<Rain> {
        let set: Vec<char> = GLYPHS[s.set].chars().collect();
        let em = s.cell * self.base;
        let t = (em * 2.0).ceil().max(4.0) as usize;
        let w = t * set.len();
        let mut mask = Surface::new(w as i32, t as i32)?;
        let mut soft = Soft::new(&self.g)?;
        let family = &self.g.rain;
        let glyphs: Vec<Laid> = set.iter().map(|c| self.g.lay(&c.to_string(), family, em, 700)).collect::<Result<_>>()?;
        soft.paint(&mask, w as i32, t as i32, Eyepiece { scale: 1.0, x: 0.0, y: 0.0, w: w as f32, h: t as f32 }, |p| {
            for (i, l) in glyphs.iter().enumerate() {
                let x = (i as f32 + 0.5) * t as f32 - (l.ink.0 + l.ink.1) / 2.0;
                unsafe { p.rt.DrawTextLayout(v(x, t as f32 / 2.0 + em * 0.36 - l.baseline), &l.layout, p.ink(WHITE, 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE) };
            }
        })?;
        let stride = mask.w as usize;
        let ink = mask.pixels();
        let mut out = vec![0u32; w * t * 3];
        for i in 0..set.len() {
            let mut cov = vec![0f32; t * t];
            for y in 0..t {
                for x in 0..t {
                    // Film-style rain is mirrored.
                    let sx = if s.set == 0 { t - 1 - x } else { x };
                    cov[y * t + x] = (ink[y * stride + i * t + sx] & 255) as f32 / 255.0;
                }
            }
            for (style, (white, glow, spread)) in [(0.0, 0.0, 0.0), (0.2, 0.55, 0.2), (0.78, 0.9, 0.34)].into_iter().enumerate() {
                let c = s.color.mix(WHITE, white);
                let halo = if glow > 0.0 { blur(&cov, t, (em * spread).round().max(1.0) as usize) } else { vec![0.0; t * t] };
                for y in 0..t {
                    for x in 0..t {
                        let a = cov[y * t + x];
                        let g = (halo[y * t + x] * glow).min(1.0) * (1.0 - a);
                        let ch = |c: f32, h: f32| ((c * a + h * g) * 255.0 + 0.5) as u32;
                        out[(style * t + y) * w + i * t + x] =
                            ((a + g) * 255.0 + 0.5) as u32 * 0x100_0000 + ch(c.0, s.color.0) * 0x1_0000 + ch(c.1, s.color.1) * 0x100 + ch(c.2, s.color.2);
                    }
                }
            }
        }
        let bmp = unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: t as u32 * 3 }, Some(out.as_ptr() as *const c_void), w as u32 * 4, &bitmap_props())? };
        Ok(Rain { sheet: s, scale: self.base, bmp, tile: t as f32 })
    }
}

/// Two box blurs, close enough to a soft glow.
fn blur(src: &[f32], n: usize, r: usize) -> Vec<f32> {
    let mut a = src.to_vec();
    for _ in 0..2 {
        for flip in [false, true] {
            let at = |i: usize, j: usize| if flip { j * n + i } else { i * n + j };
            let mut b = vec![0.0; n * n];
            for i in 0..n {
                for j in 0..n {
                    let (lo, hi) = (j.saturating_sub(r), (j + r).min(n - 1));
                    b[at(i, j)] = (lo..=hi).map(|k| a[at(i, k)]).sum::<f32>() / (2 * r + 1) as f32;
                }
            }
            a = b;
        }
    }
    a
}

impl Canvas for Pen {
    fn size(&self) -> (f32, f32) {
        (self.cur.w, self.cur.h)
    }
    fn scale(&self) -> f32 {
        self.base
    }

    fn push(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        self.stack.push(self.cur);
        let r = rect(x, y, w, h);
        let shape = (radius > 0.0).then(|| unsafe { self.g.d2d.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }) }.ok()).flatten();
        self.cur.clip = match shape {
            Some(g) => {
                self.clip_to(Some(g.into()), r);
                Clip::Layer
            }
            None => {
                unsafe { self.rt.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
                Clip::Box
            }
        };
        self.cur.x += x * self.cur.s;
        self.cur.y += y * self.cur.s;
        (self.cur.w, self.cur.h) = (w, h);
        self.aim();
    }
    fn push_look(&mut self, dx: f32, dy: f32, zoom: f32, ax: f32, alpha: f32) {
        self.stack.push(self.cur);
        let c = &mut self.cur;
        c.x += (dx + ax * (1.0 - zoom)) * c.s;
        c.y += dy * c.s;
        c.s *= zoom;
        c.alpha *= alpha;
        c.clip = Clip::None;
        self.aim();
    }
    fn pop(&mut self) {
        match self.cur.clip {
            Clip::Layer => unsafe { self.rt.PopLayer() },
            Clip::Box => unsafe { self.rt.PopAxisAlignedClip() },
            Clip::None => {}
        }
        if let Some(l) = self.stack.pop() {
            self.cur = l;
        }
        self.aim();
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color, a: f32) {
        unsafe { self.rt.FillRectangle(&rect(x, y, w, h), self.ink(c, a)) }
    }
    fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color, a: f32) {
        unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }, self.ink(c, a)) }
    }
    fn round_line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: Color, a: f32) {
        unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(x, y, w, h), radiusX: r, radiusY: r }, self.ink(c, a), width, None) }
    }
    fn line(&mut self, p: &[(f32, f32)], width: f32, c: Color, a: f32) {
        let path = || -> Result<ID2D1PathGeometry> {
            unsafe {
                let g = self.g.d2d.CreatePathGeometry()?;
                let k = g.Open()?;
                k.BeginFigure(v(p[0].0, p[0].1), D2D1_FIGURE_BEGIN_HOLLOW);
                for q in &p[1..] {
                    k.AddLine(v(q.0, q.1));
                }
                k.EndFigure(D2D1_FIGURE_END_OPEN);
                k.Close()?;
                Ok(g)
            }
        };
        if let Ok(g) = path() {
            unsafe { self.rt.DrawGeometry(&g, self.ink(c, a), width, &self.g.round) }
        }
    }
    fn fill(&mut self, p: &[(f32, f32)], c: Color, a: f32) {
        if p.len() < 3 || a * self.cur.alpha <= 0.003 {
            return;
        }
        let path = || -> Result<ID2D1PathGeometry> {
            unsafe {
                let g = self.g.d2d.CreatePathGeometry()?;
                let k = g.Open()?;
                k.BeginFigure(v(p[0].0, p[0].1), D2D1_FIGURE_BEGIN_FILLED);
                for q in &p[1..] {
                    k.AddLine(v(q.0, q.1));
                }
                k.EndFigure(D2D1_FIGURE_END_CLOSED);
                k.Close()?;
                Ok(g)
            }
        };
        if let Ok(g) = path() {
            unsafe { self.rt.FillGeometry(&g, self.ink(c, a), None) }
        }
    }
    fn eye(&mut self, x: f32, y: f32, zoom: f32, open: f32, pupil: (f32, f32), c: Color) {
        let Ok(g) = self.lids(open) else { return };
        self.push_look(x, y, zoom, 0.0, 1.0);
        let see = (open * 1.6 - 0.5).clamp(0.0, 1.0);
        if see > 0.0 {
            let shape: Option<ID2D1Geometry> = Some(g.clone().into());
            self.clip_to(shape, rect(-12.0, -12.0, 24.0, 24.0));
            unsafe {
                self.rt.FillEllipse(&D2D1_ELLIPSE { point: v(pupil.0, pupil.1), radiusX: 3.5, radiusY: 3.5 }, self.ink(c, see));
                self.rt.PopLayer();
            }
        }
        unsafe { self.rt.DrawGeometry(&g, self.ink(c, 1.0), 2.0, &self.g.round) };
        let lash = (1.0 - open * 2.2).clamp(0.0, 1.0);
        if lash > 0.0 {
            for (a, b) in [((0.0, 4.2), (0.0, 6.8)), ((-5.4, 3.2), (-6.7, 5.3)), ((5.4, 3.2), (6.7, 5.3))] {
                self.line(&[a, b], 2.0, c, lash);
            }
        }
        self.pop();
    }

    fn text_face(&mut self, name: &str) {
        if self.text.0 == name {
            return;
        }
        self.text = (name.into(), None, 1.0);
        let Some(face) = self.g.family(name) else { return };
        let mut wide = |face| self.measure("Keep me awake 0123456789 Screensaver options", Font::new(face, 100.0, 600));
        let (usual, chosen) = (wide(Face::Text), wide(face));
        self.text = (name.into(), Some(face), if chosen > 0.0 { (usual / chosen).min(1.0) } else { 1.0 });
    }
    fn family(&mut self, name: &str) -> Option<Face> {
        self.g.family(name)
    }
    fn families(&mut self) -> Vec<String> {
        self.g.families.get_or_init(|| self.g.list()).clone()
    }
    fn measure(&mut self, s: &str, f: Font) -> f32 {
        if s.is_empty() {
            0.0
        } else {
            self.laid(s, f).map_or(0.0, |l| l.width)
        }
    }
    fn text(&mut self, s: &str, f: Font, x: f32, y: f32, align: Align, c: Color, a: f32) {
        let k = match align {
            Align::Left => 0.0,
            Align::Center => 0.5,
            Align::Right => 1.0,
        };
        self.put(s, f, |l| x - l.width * k - l.left, y, c, a);
    }
    fn label(&mut self, s: &str, f: Font, cx: f32, cy: f32, c: Color, a: f32) {
        // Between centring the capitals and centring everything including tails like "p", which
        // is where the eye expects it. Every label uses the same rule, so neighbours line up.
        self.put(s, f, |l| cx - (l.ink.0 + l.ink.1) / 2.0, cy + f.size * (CAP / 2.0 - 0.055), c, a);
    }

    fn glyph(&mut self, s: Sheet, index: usize, style: usize, x: f32, y: f32, a: f32) {
        let Some(i) = self.sheet(s) else { return };
        let r = &self.rain[i];
        let half = r.tile / r.scale / 2.0;
        let from = rect(index as f32 * r.tile, style as f32 * r.tile, r.tile, r.tile);
        unsafe {
            self.rt.DrawBitmap(
                &r.bmp,
                Some(&rect(x - half, y - half, half * 2.0, half * 2.0)),
                (a * self.cur.alpha).clamp(0.0, 1.0),
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                Some(&from),
            )
        }
    }
    fn picture(&mut self, to: [f32; 4], (w, h): (usize, usize), px: &[u32], crisp: bool) {
        let i = match self.pictures.iter().position(|p| (p.0, p.1) == (w, h)) {
            Some(i) => i,
            None => match unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, None, 0, &bitmap_props()) } {
                Ok(b) => {
                    // A few sizes are in use at once. Old ones go when the window or scene changes.
                    if self.pictures.len() >= 6 {
                        self.pictures.remove(0);
                    }
                    self.pictures.push((w, h, b));
                    self.pictures.len() - 1
                }
                Err(e) => {
                    warn!("gfx", "picture failed: {e}");
                    return;
                }
            },
        };
        let b = &self.pictures[i].2;
        let mode = if crisp { D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_BITMAP_INTERPOLATION_MODE_LINEAR };
        unsafe {
            if let Err(e) = b.CopyFromMemory(None, px.as_ptr() as *const c_void, w as u32 * 4) {
                warn!("gfx", "picture copy failed: {e}");
            }
            self.rt.DrawBitmap(b, Some(&rect(to[0], to[1], to[2], to[3])), self.cur.alpha, mode, None);
        }
    }
}

/// Paints the soft shadow and coloured glow around the island into a premultiplied buffer.
/// "m" is the margin around a w by h shape with corner radius r. All in pixels.
pub fn shadow(px: &mut [u32], stride: usize, m: f32, (w, h): (f32, f32), r: f32, scale: f32, dark: f32, glow: f32, tint: Color) {
    let (tw, th) = ((w + 2.0 * m).ceil() as usize, (h + 2.0 * m).ceil() as usize);
    let drop = 6.0 * scale;
    let far = |x: f32, y: f32| {
        // Signed distance from a point to the rounded box.
        let qx = (x - m - w / 2.0).abs() - w / 2.0 + r;
        let qy = (y - m - h / 2.0).abs() - h / 2.0 + r;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
    };
    let soft = |d: f32, sigma: f32| {
        let k = d.max(0.0) / sigma;
        0.5 * (-1.05 * k - 0.45 * k * k).exp()
    };
    let (s1, s2) = (12.0 * scale, (9.0 + 8.0 * glow.min(2.0)) * scale);
    let amber = (0.42 * glow.min(1.3)).max(0.0);
    for y in 0..th {
        let row = &mut px[y * stride..y * stride + tw];
        for (x, p) in row.iter_mut().enumerate() {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = far(fx, fy);
            if d < -2.0 {
                *p = 0;
                continue;
            }
            // Fade to nothing before the edge of the window so no box is ever visible.
            let edge = (fx.min(tw as f32 - fx).min(fy).min(th as f32 - fy) / (m * 0.5)).clamp(0.0, 1.0);
            let b = dark * soft(far(fx, fy - drop), s1) * edge;
            let g = if amber > 0.0 { amber * soft(d, s2) * edge } else { 0.0 };
            let a = g + b * (1.0 - g);
            *p = ((a * 255.0) as u32) << 24 | ((g * tint.0 * 255.0) as u32) << 16 | ((g * tint.1 * 255.0) as u32) << 8 | (g * tint.2 * 255.0) as u32;
        }
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
