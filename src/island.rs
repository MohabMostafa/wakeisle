//! The island: its states, layout, input and motion.
//! Nothing here is specific to Windows. The platform layer feeds in time and input, draws the
//! result, and carries out the requests in "fx".

use std::collections::HashMap;

use crate::canvas::{Align, Canvas, Color, Face, Font, BLACK, CAP, WHITE};
use crate::config::{readable, Config, Motion, SaverKind, AMBER, SAVERS};
use crate::goo::{Duck, Goo, Shape, Walk, LAP};
use crate::rng::Rng;
use crate::savers::{Now, Place, Saver, Tick, DRIFT_COLORS, MATRIX_COLORS};
use crate::spring::Spring;
use crate::tint::{self, Lab};

/// Ready-made island colours, starting with the usual one. The hue slider reaches the rest.
const COLORS: [u32; 7] = [AMBER, 0xf5f5f7, 0xff8f8f, 0xff9ddb, 0xc3a6ff, 0x7cc8ff, 0x7be3a0];
const INK: Color = Color::hex(0xf5f5f7);
const DIM: Color = Color::hex(0xa1a1a8);
const SLEEPY: Color = Color::hex(0x98989f);
const WELL: Color = Color::hex(0x1b1b1e);
const WELL2: Color = Color::hex(0x2a2a2e);
const LIT: Color = Color::hex(0x3a3a3f);
const ON_AMBER: Color = Color::hex(0x1a1000);
const EDGE: Color = Color::hex(0x333338);

const PANEL: f32 = 384.0;
const PAD: f32 = 20.0;
const INNER: f32 = PANEL - 2.0 * PAD;
const RIGHT: f32 = PANEL - PAD;
const ROW: f32 = 44.0;
const TOP: f32 = 10.0;
/// Height of one row of screensavers, and of one font in the list.
const THUMB: f32 = 99.0;
/// Lines of pictures below the first one.
const LINES: f32 = ((SAVERS - 1) / 3) as f32;
const LINE: f32 = 38.0;
/// How visible the island is while hidden. The eye cannot see it, so neither the strip nor its glow
/// can wear an OLED screen, but it is not zero, because then Windows would not let the mouse touch it.
const UNSEEN: f32 = 0.012;
/// Seconds between two idle animations, how long one takes, and how large a scene gets.
const EVERY: f64 = 45.0;
const PLAY: f64 = 5.0;
const STAGE: (f32, f32) = (160.0, 44.0);
const NEVER: f64 = f64::INFINITY;
/// How long the mouse has to stay at the very edge to call the island back, so that merely
/// bumping into the edge on the way to a tab does not. And how long after it left the island returns.
const CALL: f64 = 0.25;
const RETURN: f64 = 0.3;
/// For how long after the mouse left it, it still opens for the mouse instead of making way.
const TRUST: f64 = 1.2;
/// Dragged aside, it stays there while the mouse is in this much of the screen at the top, where
/// tabs and title bars are, and for a moment after that.
const SECTION: f32 = 100.0;
const LINGER: f64 = 0.35;
/// How far down the very edge reaches.
const BRINK: f32 = 2.5;

const BODY: Font = Font::ui(13.0, 400);
const BOLD: Font = Font::ui(13.0, 600);
const SMALL: Font = Font::ui(12.0, 400);
const PILL: Font = Font::ui(14.0, 600);
const MINI: Font = Font::ui(12.5, 600);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Main,
    Options,
    Settings,
    /// Choosing a font, for the screensaver or for the island.
    Fonts(bool),
    /// Choosing the idle animation.
    Motions,
}

impl View {
    fn index(self) -> usize {
        match self {
            View::Main => 0,
            View::Options => 1,
            View::Settings => 2,
            View::Fonts(_) => 3,
            View::Motions => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    RestOff,
    RestOn,
    HoverOff,
    HoverOn,
    Moment,
    Panel,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flag {
    Clock,
    Seconds,
    Date,
    Battery,
    Dim,
    Hide,
    Way,
    Behind,
    Boot,
    Verbose,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    Hours,
    MatrixColor,
    Glyphs,
    Weight,
    DriftColor,
    Palette,
    Idle,
    Color,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slide {
    Walk,
    MatrixSpeed,
    Density,
    DriftBright,
    AuroraSpeed,
    AuroraBright,
    SceneSpeed,
    SceneAmount,
    SceneBright,
    Hue,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Start,
    Stop,
    Open,
    Settings,
    Options,
    Back,
    Duration(i32),
    Less,
    More,
    Saver(SaverKind),
    SaverNow,
    Message,
    Flip(Flag),
    Choose(Pick, usize),
    Slide(Slide),
    /// Opens the list of fonts, for the screensaver or for the island.
    Fonts(bool),
    /// Picks from that list. 0 is the usual font.
    Font(usize),
    /// Opens the list of idle animations, and picks from it.
    Motions,
    Motion(Motion),
    Logs,
    Quit,
}

/// Requests for the platform layer.
#[derive(Clone, PartialEq, Debug)]
pub enum Fx {
    Awake,
    Asleep(&'static str),
    Screensaver,
    Save,
    EditMessage,
    Boot(bool),
    Verbose(bool),
    Logs,
    Quit,
}

#[derive(Clone, Copy, Debug)]
pub struct Widget {
    pub rect: [f32; 4],
    pub act: Act,
}

#[derive(Clone, Copy)]
struct Fade {
    a: f32,
    wait: f32,
}

/// Where the resting island keeps its lights. It stays in the exact centre of the top edge, which
/// would wear an OLED screen if its eye and text always lit the same pixels. So they swap sides
/// and change height every time, and only return to the same place after ten times.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Spot {
    flip: bool,
    turn: usize,
}

const HEIGHTS: [f32; 10] = [0.0, 5.0, 2.0, 8.0, 3.5, 9.0, 1.0, 6.0, 4.2, 7.0];

impl Spot {
    fn next(self) -> Spot {
        Spot { flip: !self.flip, turn: (self.turn + 1) % HEIGHTS.len() }
    }
    fn down(self) -> f32 {
        HEIGHTS[self.turn]
    }
}

/// An idle animation under way. The island ends it with its lights in another place.
#[derive(Clone, Copy)]
struct Play {
    began: f64,
    motion: Motion,
    from: Spot,
    to: Spot,
    /// How many seconds it takes.
    long: f64,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// How far the usual content has given way to the animation, from 0 to 1.
fn veil(age: f64) -> f32 {
    smooth(((age - 0.1) / 0.5).min((PLAY - 0.6 - age) / 0.5) as f32)
}

/// How strongly the outline of the goo shines during its idle animation.
fn goo_sheen(age: f64, long: f64) -> f32 {
    smooth((age / 0.5).min((long - age) / 0.4) as f32)
}

/// Where the eye looks during "Look around", and how far it is open.
fn gaze(age: f64) -> ((f32, f32), f32) {
    match age {
        a if a < 0.4 => ((0.0, 0.0), 0.7),
        a if a < 1.5 => ((-3.0, 0.0), 1.0),
        a if a < 1.65 => ((0.0, 0.0), 0.05),
        a if a < 2.8 => ((3.0, 0.0), 1.0),
        a if a < 3.6 => ((0.5, -1.7), 1.0),
        a if a < 3.75 => ((0.0, 0.0), 0.05),
        _ => ((0.0, 0.0), 1.0),
    }
}

struct Press {
    act: Option<Act>,
    rect: [f32; 4],
    from: f32,
    home: f32,
    dragging: bool,
}

const IDLE_CHOICES: [i32; 5] = [1, 5, 10, 30, 0];
const DURATIONS: [i32; 5] = [0, 30, 60, 120, -1];

pub struct Island {
    pub cfg: Config,
    pub boot: bool,
    pub calm: bool,
    pub on: bool,
    pub open: bool,
    pub view: View,
    pub hover: bool,
    /// Hidden because a screensaver or a full-screen app is showing.
    pub away: bool,
    pub editing: bool,
    /// A work policy runs its own screensaver or lock, which the panel should mention.
    pub managed: bool,
    /// Seconds on a steady clock. Set before every call.
    pub t: f64,
    pub now: Now,
    pub fx: Vec<Fx>,
    /// Targets must be worked out again, or only the picture is out of date.
    pub dirty: bool,
    pub redraw: bool,
    /// Where the message field is, while the options page shows one.
    pub field: Option<[f32; 4]>,
    /// Whether the keyboard is being used, which shows the focus ring.
    pub keys: bool,

    pub w: Spring,
    pub h: Spring,
    pub cx: Spring,
    pub y: Spring,
    pub a: Spring,
    pub glow: Spring,
    ex: Spring,
    ey: Spring,
    es: Spring,
    lid: Spring,
    px: Spring,
    py: Spring,
    /// How flat it lies against the edge to make way for the mouse.
    flat: Spring,

    /// It makes way for the mouse, which was last seen here and moved at this time.
    shy: bool,
    mouse: (f32, f32),
    moved_at: f64,
    /// Since when the mouse is at the very edge, and since when it has left the island's place.
    call_at: f64,
    gone_at: f64,
    /// It is open for the mouse, which is not on its window but may be right beside it: at the edge
    /// from where it was called, or in the gap below the edge.
    called: bool,
    trust_until: f64,
    /// It was dragged aside and stays there, and since when the mouse has left the top of the screen.
    parked: bool,
    out_at: f64,
    /// On its way back from there.
    walk: Option<Walk>,
    /// The colour it takes from what is behind it: now, and where it is heading.
    tint: Option<(Lab, Lab)>,

    room: (f32, f32),
    started: f64,
    end: Option<f64>,
    moment: Option<(&'static str, f64)>,
    dim: bool,
    tuck: bool,
    fades: [Fade; 6],
    views: [f32; 5],
    ease: HashMap<u32, (f32, f32)>,
    widgets: Vec<Widget>,
    cursor: Option<(f32, f32)>,
    org: (f32, f32),
    press: Option<Press>,
    focus: Option<usize>,
    want_focus: Option<Act>,
    scroll: f32,
    scroll_max: f32,
    leave_at: f64,
    dim_at: f64,
    tuck_at: f64,
    blink_at: f64,
    open_eye_at: f64,
    nudge_at: f64,
    spot: Spot,
    /// How far a drag has pulled the island from the centre.
    tow: Option<f32>,
    play: Option<Play>,
    /// The small scene of an idle animation or its preview.
    scene: Option<(SaverKind, Saver)>,
    said: String,
    thumbs: [Saver; SAVERS],
    /// Installed fonts, read the first time the list is opened.
    fonts: Vec<String>,
    /// Bring the chosen font into view once the list is laid out.
    find_font: bool,
    hue: f32,
    /// When the page, or the animation shown on it, was chosen.
    shown: f64,
    preview: Option<Saver>,
    pictured: f64,
    rng: Rng,
}

pub fn hms(sec: f64) -> String {
    let s = sec.max(0.0).round() as u64;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

pub fn span(min: i64) -> String {
    match (min / 60, min % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Where a colour sits on the hue slider (0.05 to 1).
fn hue_of(v: u32) -> f32 {
    let c = Color::hex(v);
    let (hi, lo) = (c.0.max(c.1).max(c.2), c.0.min(c.1).min(c.2));
    let d = (hi - lo).max(0.001);
    let h = if hi == c.0 {
        ((c.1 - c.2) / d).rem_euclid(6.0)
    } else if hi == c.1 {
        (c.2 - c.0) / d + 2.0
    } else {
        (c.0 - c.1) / d + 4.0
    };
    0.05 + 0.95 * h / 6.0
}

/// The clear, light colour at a place on the hue slider.
fn hue_color(v: f32) -> u32 {
    let h = (v - 0.05) / 0.95 * 6.0;
    let ch = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        (255.0 * (1.0 - 0.62 * k.min(4.0 - k).clamp(0.0, 1.0))).round() as u32
    };
    readable(ch(5.0) << 16 | ch(3.0) << 8 | ch(1.0))
}

fn inside(r: &[f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

impl Island {
    pub fn new(cfg: Config, boot: bool, calm: bool, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let hue = hue_of(cfg.color);
        let thumbs = SaverKind::ALL.map(|k| Saver::new(k, Place::Thumb, rng.next() as u64));
        Island {
            cfg,
            boot,
            calm,
            on: false,
            open: false,
            view: View::Main,
            hover: false,
            away: false,
            editing: false,
            managed: false,
            t: 0.0,
            now: Now::default(),
            fx: vec![],
            dirty: true,
            redraw: true,
            field: None,
            keys: false,
            w: Spring::new(58.0, 270.0, 23.0),
            h: Spring::new(30.0, 270.0, 23.0),
            cx: Spring::new(0.0, 320.0, 30.0),
            y: Spring::new(-14.0, 210.0, 22.0),
            a: Spring::new(0.0, 90.0, 19.0),
            glow: Spring::new(0.0, 70.0, 12.0),
            ex: Spring::new(29.0, 300.0, 25.0),
            ey: Spring::new(15.0, 300.0, 25.0),
            es: Spring::new(0.8, 300.0, 22.0),
            lid: Spring::new(0.0, 420.0, 27.0),
            px: Spring::new(0.0, 200.0, 24.0),
            py: Spring::new(0.0, 200.0, 24.0),
            flat: Spring::new(0.0, 330.0, 23.0),
            shy: false,
            mouse: (0.0, 0.0),
            moved_at: NEVER,
            call_at: NEVER,
            gone_at: NEVER,
            called: false,
            trust_until: 0.0,
            parked: false,
            out_at: NEVER,
            walk: None,
            tint: None,
            room: (1280.0, 672.0),
            started: 0.0,
            end: None,
            moment: None,
            dim: false,
            tuck: false,
            fades: [Fade { a: 0.0, wait: 0.09 }; 6],
            views: [0.0; 5],
            ease: HashMap::new(),
            widgets: vec![],
            cursor: None,
            org: (0.0, 0.0),
            press: None,
            focus: None,
            want_focus: None,
            scroll: 0.0,
            scroll_max: 0.0,
            leave_at: NEVER,
            dim_at: NEVER,
            tuck_at: NEVER,
            blink_at: 6.0,
            open_eye_at: NEVER,
            nudge_at: EVERY,
            spot: Spot::default(),
            tow: None,
            play: None,
            scene: None,
            said: String::new(),
            thumbs,
            fonts: vec![],
            find_font: false,
            hue,
            shown: 0.0,
            preview: None,
            pictured: 0.0,
            rng,
        }
    }

    /// Tells the island how much space its monitor has.
    pub fn set_room(&mut self, w: f32, h: f32) {
        self.room = (w.max(400.0), h.max(200.0));
        self.play = None;
        self.unpark();
        self.cx.snap(self.room.0 / 2.0);
        self.dirty = true;
    }

    /// Continues a drag on another monitor.
    pub fn move_room(&mut self, w: f32, h: f32, cx: f32) {
        self.room = (w.max(400.0), h.max(200.0));
        self.cx.snap(cx);
        self.tow = Some(cx - self.room.0 / 2.0);
        if let Some(p) = &mut self.press {
            p.home = cx;
            p.from = cx;
        }
        self.dirty = true;
    }

    /// The colour the user chose for the island's text, eye and glow.
    pub fn accent(&self) -> Color {
        match self.tint {
            Some((now, _)) if self.cfg.match_behind => tint::color(now),
            _ => Color::hex(self.cfg.color),
        }
    }
    /// The colour of the eye. Closed, it is mostly grey, with a hint of what is behind it if it
    /// matches that.
    fn eye_color(&self, open: f32) -> Color {
        let least = if self.cfg.match_behind { 0.5 } else { 0.0 };
        SLEEPY.mix(self.accent(), least + (1.0 - least) * open.clamp(0.0, 1.0))
    }

    /// Whether this is a good moment to look at what is behind it: it does not move, and does not
    /// change its colour in the middle of being used.
    pub fn can_look(&self) -> bool {
        let still = !self.w.moving() && !self.cx.moving() && !self.y.moving();
        self.cfg.match_behind && still && !self.away && !self.loose() && self.press.is_none() && self.moment.is_none() && (!self.hover || self.open)
    }

    /// Takes in what is behind it, as pixels, and fades to the colour that suits it. Returns that
    /// colour when it is a new one.
    pub fn behind(&mut self, pixels: impl Iterator<Item = u32>) -> Option<Color> {
        let to = tint::suits(pixels)?;
        let usual = tint::lab(Color::hex(self.cfg.color));
        let (now, old) = self.tint.unwrap_or((usual, usual));
        // Small changes, such as a blinking cursor, are not worth a movement.
        if tint::apart(old, to) < 0.02 {
            self.tint = Some((now, old));
            return None;
        }
        self.tint = Some((now, to));
        self.redraw = true;
        Some(tint::color(to))
    }

    /// The idle animation in use, with "match" worked out.
    fn motion(&self) -> Motion {
        match self.cfg.motion {
            Motion::Match => Motion::Scene(self.cfg.saver),
            m => m,
        }
    }

    /// Plays the idle animation when one is chosen, and moves the lights of the resting island.
    pub fn stir(&mut self) {
        if self.open || self.hover || self.away || self.moment.is_some() || self.press.is_some() || self.melted() {
            return;
        }
        let motion = self.motion();
        let to = self.spot.next();
        if motion == Motion::Off || self.calm || self.tuck || self.parked {
            self.move_lights(to);
        } else {
            self.scene = None;
            self.play = Some(Play { began: self.t, motion, from: self.spot, to, long: if motion == Motion::Ooze { LAP } else { PLAY } });
            self.walk = None;
        }
        self.dirty = true;
    }

    fn move_lights(&mut self, to: Spot) {
        if self.spot != to {
            self.spot = to;
            // The text fades in at its new place while the eye crosses over.
            for m in [Mode::RestOff, Mode::RestOn] {
                self.fades[m as usize] = Fade { a: 0.0, wait: 0.2 };
            }
        }
    }

    /// The goo at the top edge, while it is on its way, and how old it is.
    fn goo(&self) -> Option<(Goo, f64)> {
        let p = self.play.filter(|p| p.motion == Motion::Ooze)?;
        let goo = Goo { room: self.room, pill: (self.w.to, self.h.to), top: (TOP + p.from.down(), TOP + p.to.down()), size: 1.0, back: p.to.flip, turn: p.to.turn };
        Some((goo, self.t - p.began))
    }
    /// The way back from where it was dragged, and for how long it has been walking.
    fn walking(&self) -> Option<(&Walk, f64)> {
        let (_, age) = self.goo()?;
        Some((self.walk.as_ref()?, age))
    }
    /// It is goo at the top edge, where clicks pass through it.
    pub fn loose(&self) -> bool {
        self.goo().is_some() || self.melted()
    }
    fn melted(&self) -> bool {
        self.shy || self.flat.moving() || self.flat.x != 0.0
    }

    /// The outline of the goo and how strongly it shines, while there is any.
    fn melt(&self) -> Option<(Shape, f32)> {
        if !self.loose() {
            return None;
        }
        let call = if self.shy { smooth(((self.t - self.call_at) / CALL).max(0.0) as f32) } else { 0.0 };
        let duck = Duck { flat: self.flat.x, mouse: self.mouse, call };
        // Beside a mouse that lies still it goes dark, as its light would not move either.
        let lit = if self.shy { 1.0 - smooth((self.t - self.moved_at - 1.2) as f32 / 0.8) } else { 1.0 };
        let sheen = smooth(self.flat.x * 2.5) * lit;
        // The outline comes and goes with the goo, as the island has none.
        let shine = |age: f64, long: f64| sheen.max(goo_sheen(age, long) * (1.0 - self.flat.x.clamp(0.0, 1.0)));
        Some(match (self.walking(), self.goo()) {
            (Some((w, age)), _) => (w.shape(age, duck), shine(age, w.long())),
            (_, Some((g, age))) => (g.shape(age, duck), shine(age, LAP)),
            _ => (Goo::still([self.cx.x - self.w.x / 2.0, self.y.x, self.w.x, self.h.x], duck), sheen),
        })
    }

    /// The part of the monitor to draw on, as x, y, width and height.
    pub fn frame(&self) -> [f32; 4] {
        if let Some((s, _)) = self.melt() {
            return s.bounds(self.room);
        }
        let (w, h) = (self.w.x.max(20.0), self.h.x.max(4.0));
        [self.cx.x - w / 2.0, self.y.x, w, h]
    }

    /// The mouse came to where the island belongs while it was at the edge, so it is back at once.
    pub fn recall(&mut self) {
        if let Some(p) = self.play {
            self.rest();
            self.move_lights(p.to);
        }
    }
    /// Whether a point of the monitor is where the resting island belongs.
    pub fn at_home(&self, x: f32, y: f32) -> bool {
        (x - self.cx.to).abs() < self.w.to / 2.0 + 10.0 && (-8.0..TOP + self.spot.down() + self.h.to + 10.0).contains(&y)
    }

    // ----- making way -----

    /// The mouse is on the island's window, at p inside it. While it rests, it makes way instead of
    /// opening, because something like the close button of a tab may be behind it.
    pub fn touch(&mut self, p: (f32, f32), sx: f32) {
        if !self.cfg.make_way || self.open || self.hover || self.away || self.press.is_some() || self.parked || self.t < self.trust_until {
            self.pointer_move(p, sx);
        } else if self.tuck {
            // Already out of the way. It comes if the mouse stays.
            self.call_at = self.call_at.min(self.t);
        } else if !self.shy {
            self.yield_to((sx, self.y.x + p.1));
        }
    }

    fn yield_to(&mut self, mouse: (f32, f32)) {
        if let Some(p) = self.play.filter(|p| p.motion != Motion::Ooze) {
            self.play = None;
            self.scene = None;
            self.move_lights(p.to);
        }
        self.shy = true;
        self.flat.to = 1.0;
        (self.mouse, self.moved_at) = (mouse, self.t);
        (self.call_at, self.gone_at) = (NEVER, NEVER);
        self.moment = None;
        self.dim = false;
        (self.dim_at, self.tuck_at, self.leave_at) = (NEVER, NEVER, NEVER);
        self.dirty = true;
    }

    /// It needs to know where the mouse is, although the mouse is not on its window.
    pub fn watching(&self) -> bool {
        self.loose() || self.called || self.call_at != NEVER || self.parked
    }

    fn unpark(&mut self) {
        self.parked = false;
        self.tow = None;
        self.dirty = true;
    }

    /// Dragged aside, it waits until the mouse has left the top of the screen. Then it walks back
    /// to the centre along the edge.
    fn mind_parking(&mut self, x: f32, y: f32) {
        let busy = self.open || self.hover || self.press.is_some() || self.moment.is_some() || self.w.moving() || self.cx.moving();
        if busy || (-8.0..SECTION).contains(&y) && (0.0..self.room.0).contains(&x) {
            self.out_at = NEVER;
            return;
        }
        self.out_at = self.out_at.min(self.t);
        if self.t - self.out_at < LINGER {
            return;
        }
        let aside = self.cx.x - self.room.0 / 2.0;
        self.unpark();
        if !self.calm {
            self.scene = None;
            let top = TOP + self.spot.down();
            // From less than half to two and a half times the usual speed, which is in the middle.
            let pace = (2.6 * (self.cfg.walk_speed - 0.5)).exp2();
            let walk = Walk::new(self.room, (self.w.to, self.h.to), (top, top), aside, pace, self.rng.next() as u64);
            self.play = Some(Play { began: self.t, motion: Motion::Ooze, from: self.spot, to: self.spot, long: walk.long() });
            self.nudge_at = self.t + walk.long() + EVERY;
            self.walk = Some(walk);
            self.cx.snap(self.room.0 / 2.0);
        }
    }

    /// Where the mouse is on the monitor. Called again and again while it is watching.
    pub fn watch(&mut self, x: f32, y: f32) {
        let t = self.t;
        let home = self.at_home(x, y);
        if self.called {
            // Between the edge and the island it counts as on the island.
            if !home && self.press.is_none() {
                self.called = false;
                self.leave_at = t + 0.22;
            }
            return;
        }
        if self.parked {
            self.mind_parking(x, y);
            return;
        }
        if self.open || self.away || self.hover {
            self.call_at = NEVER;
            return;
        }
        if !self.shy && !self.tuck {
            if self.walking().is_some_and(|(w, age)| !w.arrived(age)) {
                // Still on its way here.
            } else if home && self.cfg.make_way {
                self.yield_to((x, y));
            } else if home && self.goo().is_some() {
                self.recall();
            }
            return;
        }
        if self.mouse != (x, y) {
            (self.mouse, self.moved_at) = ((x, y), t);
        }
        // Hidden, it can be touched a little further down.
        if home && y < if self.tuck { self.h.to + 0.5 } else { BRINK } {
            self.call_at = self.call_at.min(t);
            if t - self.call_at >= CALL {
                self.wake();
                self.hover = true;
                self.called = true;
                return;
            }
        } else {
            self.call_at = NEVER;
        }
        if home || self.tuck {
            self.gone_at = NEVER;
        } else {
            self.gone_at = self.gone_at.min(t);
            if t - self.gone_at >= RETURN {
                self.shy = false;
                self.flat.to = 0.0;
                (self.dim_at, self.tuck_at) = (t + 4.0, t + 3.0);
            }
        }
    }

    fn font_name(&mut self, saver: bool) -> &mut String {
        if saver {
            &mut self.cfg.words_mut().font
        } else {
            &mut self.cfg.font
        }
    }

    fn mode(&self) -> Mode {
        match (self.open, self.moment.is_some(), self.hover, self.on) {
            (true, ..) => Mode::Panel,
            (_, true, ..) => Mode::Moment,
            (_, _, true, true) => Mode::HoverOn,
            (_, _, true, false) => Mode::HoverOff,
            (_, _, _, true) => Mode::RestOn,
            _ => Mode::RestOff,
        }
    }

    pub fn dragging(&self) -> bool {
        self.press.as_ref().is_some_and(|p| p.dragging)
    }

    /// Seconds left, or seconds so far when there is no end.
    fn seconds(&self) -> f64 {
        match self.end {
            Some(e) => e - self.t,
            None => self.t - self.started,
        }
    }
    fn mini(&self) -> String {
        let s = self.seconds();
        match self.end {
            Some(_) => span(((s / 60.0).ceil() as i64).max(1)),
            None if s < 60.0 => "On".into(),
            None => span((s / 60.0) as i64),
        }
    }

    // ----- actions -----

    pub fn start(&mut self) {
        if self.on {
            return;
        }
        self.on = true;
        self.retime();
        self.wake();
        if !self.open {
            self.say("Wide awake");
        }
        if !self.calm {
            self.glow.v = 14.0;
            self.lid.v = 6.0;
            if self.open {
                self.es.v = 5.0;
            }
        }
        self.blink_at = self.t + 6.0;
        self.fx.push(Fx::Awake);
        self.dirty = true;
    }

    pub fn stop(&mut self, why: &'static str) {
        if !self.on {
            return;
        }
        self.on = false;
        self.end = None;
        if !self.open {
            self.wake();
            self.say(if why == "timer" { "Time’s up" } else { "Sleep is back on" });
        }
        self.fx.push(Fx::Asleep(why));
        self.dirty = true;
    }

    fn retime(&mut self) {
        self.started = self.t;
        let m = self.cfg.minutes();
        self.end = (m > 0).then_some(self.t + m as f64 * 60.0);
    }

    fn say(&mut self, s: &'static str) {
        self.moment = Some((s, self.t + 1.35));
    }

    pub fn open_panel(&mut self, keyboard: bool) {
        self.open = true;
        self.keys = keyboard;
        self.moment = None;
        self.show(View::Main);
        self.want_focus = keyboard.then_some(if self.on { Act::Stop } else { Act::Start });
        self.wake();
    }

    pub fn close_panel(&mut self) {
        if self.open {
            self.open = false;
            self.hover = false;
            self.editing = false;
            self.keys = false;
            self.focus = None;
            self.preview = None;
            self.rest();
            self.dirty = true;
        }
    }

    fn show(&mut self, v: View) {
        self.view = v;
        self.shown = self.t;
        self.scene = None;
        self.scroll = 0.0;
        self.focus = None;
        self.editing = false;
        self.preview = (v == View::Options).then(|| Saver::new(self.cfg.saver, Place::Preview, self.rng.next() as u64));
        self.dirty = true;
    }

    /// Un-dims, and cancels any plan to dim or hide.
    pub fn wake(&mut self) {
        if self.loose() {
            // It was somewhere along the edge, so it comes out of the top again.
            (self.w.x, self.h.x, self.y.x) = (34.0, 14.0, -8.0);
        }
        self.shy = false;
        self.called = false;
        self.flat.snap(0.0);
        self.call_at = NEVER;
        self.play = None;
        self.dim = false;
        self.tuck = false;
        self.dim_at = NEVER;
        self.tuck_at = NEVER;
        self.dirty = true;
    }

    /// Plans to dim (and maybe hide) if nothing happens.
    pub fn rest(&mut self) {
        self.wake();
        self.dim_at = self.t + 4.0;
        self.tuck_at = self.t + 3.0;
    }

    pub fn set_away(&mut self, away: bool) {
        if self.away != away {
            self.away = away;
            self.close_panel();
            self.hover = false;
            self.press = None;
            self.moment = None;
            self.unpark();
            self.rest();
        }
    }

    pub fn act(&mut self, a: Act) {
        let mut save = true;
        match a {
            Act::Start => self.start(),
            Act::Stop => self.stop("button"),
            Act::Open => self.open_panel(self.keys),
            Act::Settings => self.show(View::Settings),
            Act::Options => self.show(View::Options),
            Act::Back => self.show(match self.view {
                View::Fonts(true) => View::Options,
                View::Fonts(false) | View::Motions => View::Settings,
                _ => View::Main,
            }),
            Act::Fonts(saver) => {
                self.show(View::Fonts(saver));
                self.find_font = true;
            }
            Act::Motions => self.show(View::Motions),
            Act::Motion(m) => {
                self.cfg.motion = m;
                // Show it from the start.
                self.shown = self.t;
                self.scene = None;
            }
            Act::Font(i) => {
                let name = if i == 0 { String::new() } else { self.fonts.get(i - 1).cloned().unwrap_or_default() };
                if let View::Fonts(saver) = self.view {
                    *self.font_name(saver) = name;
                }
            }
            Act::Duration(d) => {
                self.cfg.duration = d;
                self.retime();
            }
            Act::Less | Act::More => {
                self.cfg.custom = (self.cfg.custom + if a == Act::Less { -15 } else { 15 }).clamp(15, 720);
                self.retime();
            }
            Act::Saver(k) => self.cfg.saver = k,
            Act::SaverNow => self.fx.push(Fx::Screensaver),
            Act::Message => {
                self.editing = true;
                self.fx.push(Fx::EditMessage);
            }
            Act::Flip(f) => {
                let v = !self.flag(f);
                match f {
                    Flag::Clock => self.cfg.words_mut().clock = v,
                    Flag::Seconds => self.cfg.words_mut().seconds = v,
                    Flag::Date => self.cfg.words_mut().date = v,
                    Flag::Battery => self.cfg.words_mut().battery = v,
                    Flag::Dim => self.cfg.dim = v,
                    Flag::Hide => self.cfg.hide = v,
                    Flag::Way => self.cfg.make_way = v,
                    Flag::Behind => {
                        self.cfg.match_behind = v;
                        self.tint = None;
                    }
                    Flag::Verbose => {
                        self.cfg.verbose = v;
                        self.fx.push(Fx::Verbose(v));
                    }
                    Flag::Boot => {
                        self.boot = v;
                        self.fx.push(Fx::Boot(v));
                    }
                }
            }
            Act::Choose(p, i) => match p {
                Pick::Hours => self.cfg.words_mut().h24 = i == 0,
                Pick::MatrixColor => self.cfg.matrix_color = i,
                Pick::Glyphs => self.cfg.glyphs = i,
                Pick::Weight => self.cfg.weight = i,
                Pick::DriftColor => self.cfg.drift_color = i,
                Pick::Palette => self.cfg.palette = i,
                Pick::Idle => self.cfg.idle = IDLE_CHOICES[i],
                Pick::Color => {
                    self.cfg.match_behind = false;
                    self.cfg.color = COLORS[i];
                    self.hue = hue_of(COLORS[i]);
                }
            },
            Act::Logs => self.fx.push(Fx::Logs),
            Act::Quit => self.fx.push(Fx::Quit),
            Act::Slide(_) => save = false,
        }
        if save
            && !matches!(
                a,
                Act::Start
                    | Act::Stop
                    | Act::Open
                    | Act::Settings
                    | Act::Options
                    | Act::Back
                    | Act::Fonts(_)
                    | Act::Motions
                    | Act::SaverNow
                    | Act::Message
                    | Act::Logs
                    | Act::Quit
                    | Act::Flip(Flag::Boot)
            )
        {
            self.fx.push(Fx::Save);
        }
        self.dirty = true;
    }

    fn flag(&self, f: Flag) -> bool {
        match f {
            Flag::Clock => self.cfg.words().clock,
            Flag::Seconds => self.cfg.words().seconds,
            Flag::Date => self.cfg.words().date,
            Flag::Battery => self.cfg.words().battery,
            Flag::Dim => self.cfg.dim,
            Flag::Hide => self.cfg.hide,
            Flag::Way => self.cfg.make_way,
            Flag::Behind => self.cfg.match_behind,
            Flag::Boot => self.boot,
            Flag::Verbose => self.cfg.verbose,
        }
    }

    fn slider(&mut self, s: Slide) -> &mut f32 {
        let scene = self.cfg.saver.scene().unwrap_or(0);
        match s {
            Slide::SceneSpeed => &mut self.cfg.scenes[scene].speed,
            Slide::SceneAmount => &mut self.cfg.scenes[scene].amount,
            Slide::SceneBright => &mut self.cfg.scenes[scene].bright,
            Slide::Hue => &mut self.hue,
            Slide::Walk => &mut self.cfg.walk_speed,
            Slide::MatrixSpeed => &mut self.cfg.matrix_speed,
            Slide::Density => &mut self.cfg.density,
            Slide::DriftBright => &mut self.cfg.drift_bright,
            Slide::AuroraSpeed => &mut self.cfg.aurora_speed,
            Slide::AuroraBright => &mut self.cfg.aurora_bright,
        }
    }

    fn slide(&mut self, s: Slide, v: f32) {
        *self.slider(s) = v.clamp(0.05, 1.0);
        if s == Slide::Hue {
            self.cfg.match_behind = false;
            self.cfg.color = hue_color(self.hue);
        }
    }

    // ----- input -----

    /// p is inside the island, sx is across the monitor.
    pub fn pointer_move(&mut self, p: (f32, f32), sx: f32) {
        self.cursor = Some(p);
        self.called = false;
        self.leave_at = NEVER;
        self.redraw = true;
        if self.keys {
            self.keys = false;
            self.focus = None;
        }
        if !self.hover {
            self.hover = true;
            self.wake();
        }
        let (mut slid, mut drag) = (None, None);
        if let Some(pr) = &mut self.press {
            if let Some(Act::Slide(s)) = pr.act {
                slid = Some((s, pr.rect));
            } else if !self.open {
                if !pr.dragging && (sx - pr.from).abs() > 5.0 {
                    pr.dragging = true;
                }
                if pr.dragging {
                    drag = Some(pr.home + sx - pr.from);
                }
            }
        }
        if let Some((s, r)) = slid {
            self.slide(s, 0.05 + 0.95 * ((p.0 - r[0]) / r[2]).clamp(0.0, 1.0));
        }
        if let Some(c) = drag {
            self.tow = Some(c - self.room.0 / 2.0);
            self.dirty = true;
        }
        if self.on && !self.calm {
            let (dx, dy) = (p.0 - self.ex.to, p.1 - self.ey.to);
            let d = dx.hypot(dy).max(1.0);
            let q = (d / 90.0).min(1.0);
            self.px.to = dx / d * 3.0 * q;
            self.py.to = dy / d * 1.7 * q;
        }
    }

    pub fn pointer_leave(&mut self) {
        self.cursor = None;
        self.redraw = true;
        // Making way also takes the mouse off the window, but that is not leaving.
        if self.press.is_some() || !self.hover {
            return;
        }
        if (self.cfg.make_way || self.parked) && !self.open {
            // Coming out of the edge, the window passes under the mouse that called it, and moves on.
            // So where the mouse is decides, not whether it is on the window.
            self.called = true;
        } else {
            self.leave_at = self.t + 0.22;
        }
    }

    pub fn pointer_down(&mut self, p: (f32, f32), sx: f32) {
        self.pointer_move(p, sx);
        let hit = self.widgets.iter().find(|w| inside(&w.rect, p)).copied();
        self.press = Some(Press { act: hit.map(|w| w.act), rect: hit.map_or([0.0; 4], |w| w.rect), from: sx, home: self.cx.to, dragging: false });
        if let Some(Widget { act: Act::Slide(_), .. }) = hit {
            self.pointer_move(p, sx);
        }
    }

    pub fn pointer_up(&mut self, p: (f32, f32)) {
        let Some(pr) = self.press.take() else { return };
        self.redraw = true;
        // The mouse may have left the window meanwhile, or the island still be catching up with it.
        self.called = self.hover && !self.open;
        if pr.dragging {
            // It stays where it was dropped, unless that is the centre anyway.
            self.parked = self.tow.is_some_and(|d| d.abs() > 24.0);
            if !self.parked {
                self.tow = None;
            }
            self.out_at = NEVER;
            self.dirty = true;
            self.fx.push(Fx::Save);
        } else if let Some(Act::Slide(_)) = pr.act {
            self.fx.push(Fx::Save);
        } else if let Some(a) = pr.act {
            if self.widgets.iter().any(|w| w.act == a && inside(&w.rect, p)) {
                self.act(a);
            }
        }
    }

    pub fn pointer_cancel(&mut self) {
        self.press = None;
        self.unpark();
    }

    pub fn wheel(&mut self, notches: f32) {
        // The list of fonts is long.
        let step = if matches!(self.view, View::Fonts(_)) { 160.0 } else { 60.0 };
        let s = (self.scroll - notches * step).clamp(0.0, self.scroll_max);
        if s != self.scroll {
            self.scroll = s;
            self.editing = false;
            self.redraw = true;
        }
    }

    /// Returns true when the key was used.
    pub fn key(&mut self, k: Key) -> bool {
        if !self.open {
            return false;
        }
        self.keys = true;
        self.redraw = true;
        let n = self.widgets.len();
        let step = |f: Option<usize>, d: i32| (n > 0).then(|| f.map_or(if d > 0 { 0 } else { n - 1 }, |i| (i as i32 + d).rem_euclid(n as i32) as usize));
        let cur = self.focus.and_then(|i| self.widgets.get(i)).map(|w| w.act);
        // The control that led to this page.
        let back = match self.view {
            View::Settings => Act::Settings,
            View::Fonts(saver) => Act::Fonts(saver),
            View::Motions => Act::Motions,
            _ => Act::Options,
        };
        match k {
            Key::Next => self.focus = step(self.focus, 1),
            Key::Back => self.focus = step(self.focus, -1),
            Key::Left | Key::Right => {
                let d = if k == Key::Right { 1 } else { -1 };
                if let Some(Act::Slide(s)) = cur {
                    let v = *self.slider(s) + 0.05 * d as f32;
                    self.slide(s, v);
                    self.fx.push(Fx::Save);
                } else {
                    self.focus = step(self.focus, d);
                }
            }
            Key::Press => {
                if let Some(a) = cur {
                    self.act(a);
                    self.want_focus = match a {
                        Act::Start => Some(Act::Stop),
                        Act::Stop => Some(Act::Start),
                        Act::Settings | Act::Options | Act::Fonts(_) | Act::Motions => Some(Act::Back),
                        Act::Back => Some(back),
                        _ => None,
                    };
                }
            }
            Key::Escape => {
                if self.view == View::Main {
                    self.close_panel();
                } else {
                    self.act(Act::Back);
                    self.want_focus = Some(back);
                }
            }
        }
        // Keep the focused control in view.
        if let Some(w) = self.focus.and_then(|i| self.widgets.get(i)) {
            let (top, bottom) = (w.rect[1] - 12.0, w.rect[1] + w.rect[3] + 12.0);
            let h = self.h.to;
            if bottom > h {
                self.scroll = (self.scroll + bottom - h).min(self.scroll_max);
            } else if top < 0.0 {
                self.scroll = (self.scroll + top).max(0.0);
            }
        }
        true
    }

    // ----- time -----

    /// Runs anything that has come due.
    pub fn tick(&mut self) {
        let t = self.t;
        if self.end.is_some_and(|e| t >= e) {
            self.stop("timer");
        }
        if self.moment.is_some_and(|m| t >= m.1) {
            self.moment = None;
            self.dirty = true;
            if !self.hover {
                self.rest();
            }
        }
        if t >= self.leave_at {
            self.leave_at = NEVER;
            self.hover = false;
            if !self.open {
                self.rest();
                self.trust_until = t + TRUST;
            }
            self.dirty = true;
        }
        if t >= self.dim_at {
            self.dim_at = NEVER;
            self.dim = self.cfg.dim;
            self.dirty = true;
        }
        if t >= self.tuck_at {
            // Dragged aside, it first has to find its way back.
            self.tuck_at = if self.parked || self.play.is_some() { t + 1.0 } else { NEVER };
            self.tuck = self.cfg.hide && self.tuck_at == NEVER;
            self.dirty = true;
        }
        if t >= self.blink_at {
            self.blink_at = t + self.rng.range(7.0, 13.0) as f64;
            if self.on && !self.dim && !self.calm && !self.away {
                self.lid.to = 0.05;
                self.open_eye_at = t + 0.13;
            }
        }
        if t >= self.open_eye_at {
            self.open_eye_at = NEVER;
            self.lid.to = self.on as u8 as f32;
        }
        if t >= self.nudge_at {
            self.nudge_at = t + EVERY;
            self.stir();
        }
        if let Some(p) = self.play {
            let age = t - p.began;
            if age >= p.long {
                if let Some((g, _)) = self.goo() {
                    // The springs carry on where the goo stops.
                    let [w, h, y] = g.landing();
                    ((self.w.x, self.w.v), (self.h.x, self.h.v), (self.y.x, self.y.v)) = (w, h, y);
                    self.fades[self.mode() as usize] = Fade { a: 1.0, wait: 0.0 };
                }
                self.play = None;
                self.walk = None;
                self.scene = None;
                self.spot = p.to;
            } else if age > p.long / 2.0 {
                self.move_lights(p.to);
            }
            self.dirty = true;
        }
        if self.on {
            let s = if self.open || self.hover { hms(self.seconds()) } else { self.mini() };
            if s != self.said {
                self.said = s;
                self.redraw = true;
                self.dirty |= !self.open;
            }
        }
    }

    /// The mouse is over something that can be clicked.
    pub fn pointing(&self) -> bool {
        !self.dragging() && self.cursor.is_some_and(|p| self.widgets.iter().any(|w| inside(&w.rect, p)))
    }

    /// When tick next needs to run, in seconds from now.
    pub fn due(&self) -> f64 {
        let mut at = [self.leave_at, self.dim_at, self.tuck_at, self.open_eye_at, self.nudge_at, self.end.unwrap_or(NEVER), self.moment.map_or(NEVER, |m| m.1)]
            .into_iter()
            .fold(NEVER, f64::min);
        if self.on {
            if !self.dim {
                at = at.min(self.blink_at);
            }
            let every = if self.open || self.hover { 1.0 } else { 60.0 };
            at = at.min(self.t + every - (self.t - self.started).rem_euclid(every) + 0.005);
        }
        (at - self.t).max(0.0)
    }

    /// True while pictures inside the panel keep moving.
    pub fn live(&self) -> bool {
        self.play.is_some() || self.open && !self.away && (self.view == View::Options || matches!(self.view, View::Main | View::Motions) && !self.calm)
    }

    fn springs(&mut self) -> [&mut Spring; 13] {
        [
            &mut self.w,
            &mut self.h,
            &mut self.cx,
            &mut self.y,
            &mut self.a,
            &mut self.glow,
            &mut self.ex,
            &mut self.ey,
            &mut self.es,
            &mut self.lid,
            &mut self.px,
            &mut self.py,
            &mut self.flat,
        ]
    }

    /// Advances all motion. Returns true while anything still moves.
    pub fn step(&mut self, dt: f32) -> bool {
        let calm = self.calm;
        // Once the mouse lies still beside it, nothing moves any more.
        let mut busy = self.goo().is_some() || self.shy && self.t - self.moved_at < 2.2;
        for (i, s) in self.springs().into_iter().enumerate() {
            // Reduced motion keeps gentle fades (alpha and glow) and drops movement.
            if calm && i != 4 && i != 5 {
                s.snap(s.to);
            }
            busy |= s.step(dt);
        }
        let on = self.mode() as usize;
        let hidden = self.tuck && !self.open && !self.hover && self.moment.is_none();
        for (i, f) in self.fades.iter_mut().enumerate() {
            if i == on && !hidden {
                if f.wait > 0.0 {
                    f.wait -= dt;
                    busy = true;
                } else if f.a < 1.0 {
                    f.a = (f.a + dt / 0.26).min(1.0);
                    busy = true;
                }
            } else {
                f.wait = 0.09;
                if f.a > 0.0 {
                    f.a = (f.a - dt / 0.12).max(0.0);
                    busy = true;
                }
            }
        }
        for (i, v) in self.views.iter_mut().enumerate() {
            let to = (i == self.view.index()) as u8 as f32;
            if *v != to {
                *v = if calm {
                    to
                } else if to > *v {
                    (*v + dt / 0.28).min(1.0)
                } else {
                    (*v - dt / 0.12).max(0.0)
                };
                busy = true;
            }
        }
        if let Some((now, to)) = &mut self.tint {
            if now != to {
                let k = 1.0 - (-dt * 3.2).exp();
                (0..3).for_each(|i| now[i] += (to[i] - now[i]) * k);
                if tint::apart(*now, *to) < 0.003 {
                    *now = *to;
                }
                busy = true;
            }
        }
        for e in self.ease.values_mut() {
            if e.0 != e.1 {
                e.0 += (e.1 - e.0) * (1.0 - (-dt * 18.0).exp());
                if calm || (e.1 - e.0).abs() < 0.01 {
                    e.0 = e.1;
                }
                busy = true;
            }
        }
        busy
    }

    // ----- layout and drawing -----

    fn panel_height(&self, v: View) -> f32 {
        match v {
            View::Main => 382.0 + LINES * THUMB + if self.cfg.duration < 0 { 40.0 } else { 0.0 } + if self.warns() { 22.0 } else { 0.0 },
            View::Options => {
                let rows = match self.cfg.saver {
                    SaverKind::Matrix => 10.0,
                    _ => 9.0,
                } + self.now.battery.is_some() as u8 as f32;
                232.0 + rows * ROW + PAD + if self.blank() { 32.0 } else { 0.0 }
            }
            View::Motions => 146.0 + Motion::all().count() as f32 * LINE + PAD,
            View::Settings => 66.0 + 12.0 * ROW + 14.0 + 36.0 + 34.0 + 10.0,
            View::Fonts(_) => 66.0 + (self.fonts.len() + 1) as f32 * LINE + PAD,
        }
    }

    fn warns(&self) -> bool {
        self.on && self.managed
    }

    /// Drift with nothing to show.
    fn blank(&self) -> bool {
        let o = self.cfg.words();
        self.cfg.saver == SaverKind::Drift && !o.clock && !o.date && o.message.trim().is_empty() && self.now.power(o).is_none()
    }

    fn steady(s: &str) -> String {
        s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
    }

    /// Works out where everything should move to.
    pub fn retarget(&mut self, c: &mut dyn Canvas) {
        self.dirty = false;
        self.redraw = true;
        c.text_face(&self.cfg.font);
        if self.fonts.is_empty() && matches!(self.view, View::Fonts(_)) {
            self.fonts = c.families();
        }
        let m = self.mode();
        let (mut w, mut h) = match m {
            // Only the closed eye, with the same space on both sides.
            Mode::RestOff => (46.0, 30.0),
            Mode::RestOn => (37.0 + c.measure(&Self::steady(&self.mini()), MINI) + 14.0, 30.0),
            Mode::HoverOff => (47.0 + c.measure("Keep me awake", PILL) + 12.0 + 37.0, 44.0),
            Mode::HoverOn => (47.0 + c.measure(&Self::steady(&hms(self.seconds())), PILL) + 14.0 + c.measure("Stop", BOLD) + 28.0 + 4.0 + 37.0, 44.0),
            Mode::Moment => (176.0, 88.0),
            Mode::Panel => {
                let full = self.panel_height(self.view);
                let h = full.min(self.room.1 - 2.0 * TOP);
                self.scroll_max = full - h;
                if let (View::Fonts(saver), true) = (self.view, std::mem::take(&mut self.find_font)) {
                    let name = self.font_name(saver).clone();
                    let at = self.fonts.iter().position(|f| *f == name).map_or(0, |i| i + 1);
                    self.scroll = 66.0 + at as f32 * LINE - h / 2.0;
                }
                self.scroll = self.scroll.clamp(0.0, self.scroll_max);
                (PANEL, h)
            }
        };
        let rest = matches!(m, Mode::RestOff | Mode::RestOn);
        let tucked = self.tuck && rest;
        let (ex, ey, mut es) = match m {
            Mode::Panel => (42.0, 42.0, if self.view == View::Main { 1.65 } else { 0.0 }),
            Mode::Moment => (w / 2.0, 33.0, 1.7),
            Mode::RestOff => (w / 2.0, h / 2.0, 0.8),
            Mode::RestOn => (if self.spot.flip { w - 20.0 } else { 20.0 }, h / 2.0, 0.8),
            _ => (26.0, h / 2.0, 0.98),
        };
        let play = self.play.filter(|_| rest && !tucked).map(|p| (p.motion, self.t - p.began));
        if let Some((motion, age)) = play {
            if veil(age) > 0.0 && age < PLAY - 1.0 {
                match motion {
                    Motion::Scene(_) => ((w, h), es) = (STAGE, 0.0),
                    Motion::Breathe => ((w, h), es) = ((30.0, 30.0), 0.0),
                    _ => {}
                }
            }
        }
        if tucked {
            // Wider than it is shown on the way out, as it has to be found without being seen.
            (w, h) = (120.0, 4.0);
        }
        self.w.to = w;
        self.h.to = h;
        (self.ex.to, self.ey.to) = if tucked { (w / 2.0, h / 2.0) } else { (ex, ey) };
        self.es.to = if tucked { 0.0 } else { es };
        let lim = w / 2.0 + 8.0;
        self.cx.to = (self.room.0 / 2.0 + self.tow.unwrap_or(0.0)).clamp(lim, (self.room.0 - lim).max(lim));
        self.y.to = if self.away {
            -14.0
        } else if tucked {
            0.0
        } else {
            TOP + if rest { self.spot.down() } else { 0.0 }
        };
        self.a.to = if self.away {
            0.0
        } else if tucked {
            UNSEEN
        } else if self.dim && rest {
            // Bright enough to enjoy while it moves.
            match play {
                Some((Motion::Ooze, _)) => 1.0,
                Some(_) => 0.85,
                None => 0.45,
            }
        } else {
            1.0
        };
        if self.open_eye_at == NEVER {
            self.lid.to = self.on as u8 as f32;
        }
        // While choosing a colour the glow shows it, even when switched off. At rest it goes out, as it
        // would light a ring around the same place for hours.
        let ring = !(self.dim && rest);
        self.glow.to = if self.on && ring || self.open && self.view == View::Settings { 0.5 } else { 0.0 };
        if !self.hover && !self.open {
            (self.px.to, self.py.to) = (0.0, 0.0);
            if let Some((Motion::Look, age)) = play {
                let (at, open) = gaze(age);
                (self.px.to, self.py.to) = at;
                // Asleep, it only peeks.
                self.lid.to = if self.on {
                    open
                } else if age < PLAY - 1.0 {
                    open * 0.6
                } else {
                    0.0
                };
            }
        }
    }

    pub fn draw(&mut self, c: &mut dyn Canvas) {
        self.redraw = false;
        c.text_face(&self.cfg.font);
        let accent = self.accent();
        self.widgets.clear();
        self.field = None;
        if let Some((s, sheen)) = self.melt() {
            let [x, y, ..] = s.bounds(self.room);
            c.push_look(-x, -y, 1.0, 0.0, 1.0);
            self.draw_goo(c, &s, 0.4 * sheen, |i, c| i.draw_pill(c, i.mode(), false));
            c.pop();
            return;
        }
        let (w, h) = (self.w.x.max(20.0), self.h.x.max(4.0));
        let radius = (h / 2.0).min(34.0);
        c.round(0.0, 0.0, w, h, radius, BLACK, 1.0);
        c.push(0.0, 0.0, w, h, radius);
        let current = self.mode();
        for m in [Mode::RestOff, Mode::RestOn, Mode::HoverOff, Mode::HoverOn, Mode::Moment, Mode::Panel] {
            let a = self.fades[m as usize].a;
            let rec = m == current && !self.away;
            if a <= 0.0 && !rec {
                continue;
            }
            let ease = 1.0 - (1.0 - a).powi(3);
            // An idle animation takes the place of the timer.
            let hush = match self.play {
                Some(p) if matches!(m, Mode::RestOff | Mode::RestOn) && p.motion != Motion::Look => 1.0 - veil(self.t - p.began),
                _ => 1.0,
            };
            c.push_look(0.0, 0.0, if self.calm { 1.0 } else { 0.95 + 0.05 * ease }, w / 2.0, a * a * (3.0 - 2.0 * a) * hush);
            match m {
                Mode::Panel => self.draw_panel(c, rec, w, h),
                _ => self.draw_pill(c, m, rec),
            }
            c.pop();
        }
        if let Some(Play { motion: Motion::Scene(k), began, .. }) = self.play {
            self.draw_scene(c, k, (w - STAGE.0) / 2.0, (h - STAGE.1) / 2.0, veil(self.t - began));
        }
        let open = self.lid.x.clamp(0.0, 1.08);
        if self.es.x > 0.02 {
            c.eye(self.ex.x, self.ey.x, self.es.x, open, (self.px.x, self.py.x), self.eye_color(open));
        }
        if let Some(a) = self.want_focus {
            if let Some(i) = self.widgets.iter().position(|w| w.act == a) {
                self.focus = Some(i);
                self.want_focus = None;
            }
        }
        if let (true, Some(f)) = (self.keys, self.focus.and_then(|i| self.widgets.get(i))) {
            let r = f.rect;
            c.round_line(r[0] - 3.0, r[1] - 3.0, r[2] + 6.0, r[3] + 6.0, (r[3] / 2.0 + 3.0).min(17.0), 2.0, accent, 1.0);
        }
        c.pop();
        if self.open || self.play.is_some() {
            self.pictured = self.t;
        }
    }

    /// The goo with its eye, and with the words of the island while it is still one.
    fn draw_goo(&mut self, c: &mut dyn Canvas, s: &Shape, sheen: f32, words: impl FnOnce(&mut Self, &mut dyn Canvas)) {
        let accent = self.accent();
        s.draw(c, accent, sheen);
        let (x, y, zoom, goo) = s.eye;
        let (mut at, mut open, mut size) = ((x, y), 1.0f32, zoom);
        if self.open {
            // In the preview it is always awake.
        } else {
            open = self.lid.x.clamp(0.0, 1.08) * (1.0 - goo) + goo * if self.on { 0.95 } else { s.dream };
            // It peeks at what it makes way for.
            open = open.max(0.9 * smooth(self.flat.x * 3.0));
            if !self.on {
                open = open.max(s.dream);
            }
        }
        open *= s.lid;
        if let Some([px, py, ..]) = s.pill {
            let home = if self.open { (px + 20.0, py + 15.0) } else { (px + self.ex.x, py + self.ey.x) };
            at = (home.0 + (x - home.0) * goo, home.1 + (y - home.1) * goo);
            let own = if self.open { 0.8 } else { self.es.x };
            size = own + (zoom - own) * goo;
            if s.words > 0.0 {
                c.push_look(px, py, 1.0, 0.0, s.words);
                words(self, c);
                c.pop();
            }
        }
        size *= s.near;
        if size < 0.05 {
            return;
        }
        c.eye(at.0, at.1, size, open, s.look, self.eye_color(open));
    }

    /// A tiny version of a screensaver, for the island itself.
    fn draw_scene(&mut self, c: &mut dyn Canvas, k: SaverKind, x: f32, y: f32, a: f32) {
        if self.scene.as_ref().is_none_or(|s| s.0 != k) {
            self.scene = Some((k, Saver::new(k, Place::Thumb, self.rng.next() as u64)));
        }
        let (t, dt) = self.tick_for();
        c.push_look(x, y, 1.0, 0.0, a);
        c.push(0.0, 0.0, STAGE.0, STAGE.1, STAGE.1 / 2.0);
        if let Some((_, s)) = &mut self.scene {
            s.frame(c, &Tick { cfg: &self.cfg, now: &self.now, t, dt, calm: self.calm });
        }
        c.pop();
        c.pop();
    }

    fn add(&mut self, rec: bool, r: [f32; 4], act: Act) -> bool {
        let r = [r[0] + self.org.0, r[1] + self.org.1, r[2], r[3]];
        if rec {
            self.widgets.push(Widget { rect: r, act });
        }
        rec && self.cursor.is_some_and(|p| inside(&r, p))
    }

    fn glide(&mut self, id: u32, to: f32) -> f32 {
        let e = self.ease.entry(id).or_insert((to, to));
        e.1 = to;
        e.0
    }

    fn draw_pill(&mut self, c: &mut dyn Canvas, m: Mode, rec: bool) {
        self.org = (0.0, 0.0);
        let accent = self.accent();
        let base = |cy: f32, f: Font| cy + f.size * CAP / 2.0;
        match m {
            Mode::RestOff | Mode::RestOn => {
                if m == Mode::RestOn {
                    c.text(&self.mini(), MINI, if self.spot.flip { 14.0 } else { 37.0 }, base(15.0, MINI), Align::Left, accent, 1.0);
                }
                let (w, h) = (self.w.to, self.h.to);
                self.add(rec, [0.0, 0.0, w, h], Act::Open);
            }
            Mode::HoverOff => {
                let tw = c.measure("Keep me awake", PILL);
                let hot = self.add(rec, [0.0, 0.0, 47.0 + tw + 12.0, 44.0], Act::Start);
                c.text("Keep me awake", PILL, 47.0, base(22.0, PILL), Align::Left, if hot { accent.mix(WHITE, 0.45) } else { accent }, 1.0);
                self.round_icon(c, rec, 47.0 + tw + 12.0, 7.0, Icon::Down, Act::Open);
            }
            Mode::HoverOn => {
                let s = hms(self.seconds());
                let tw = c.measure(&Self::steady(&s), PILL);
                c.text(&s, PILL, 47.0, base(22.0, PILL), Align::Left, accent, 1.0);
                let bw = c.measure("Stop", BOLD) + 28.0;
                let x = 47.0 + tw + 14.0;
                self.button(c, rec, [x, 7.0, bw, 30.0], "Stop", BOLD, WELL2, LIT, INK, Act::Stop);
                self.round_icon(c, rec, x + bw + 4.0, 7.0, Icon::Down, Act::Open);
            }
            Mode::Moment => {
                let s = self.moment.map_or("", |m| m.0);
                c.label(s, PILL, 88.0, 67.0, accent, 1.0);
            }
            Mode::Panel => {}
        }
    }

    fn button(&mut self, c: &mut dyn Canvas, rec: bool, r: [f32; 4], s: &str, f: Font, bg: Color, hot: Color, ink: Color, act: Act) {
        let over = self.add(rec, r, act);
        let down = over && self.press.as_ref().is_some_and(|p| p.act == Some(act));
        let k = if down { 0.0125 } else { 0.0 };
        let r = [r[0] + r[2] * k, r[1] + r[3] * k, r[2] * (1.0 - 2.0 * k), r[3] * (1.0 - 2.0 * k)];
        c.round(r[0], r[1], r[2], r[3], (r[3] / 2.0).min(15.0), if over { hot } else { bg }, 1.0);
        c.label(s, f, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, ink, 1.0);
    }

    fn round_icon(&mut self, c: &mut dyn Canvas, rec: bool, x: f32, y: f32, icon: Icon, act: Act) {
        let over = self.add(rec, [x, y, 30.0, 30.0], act);
        c.round(x, y, 30.0, 30.0, 15.0, if over { LIT } else { WELL }, 1.0);
        let k = 14.0 / 16.0;
        let at = |px: f32, py: f32| (x + 8.0 + px * k, y + 8.0 + py * k);
        let mut line = |p: &[(f32, f32)]| {
            let v: Vec<_> = p.iter().map(|p| at(p.0, p.1)).collect();
            c.line(&v, 1.75, INK, 1.0);
        };
        match icon {
            Icon::Down => line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)]),
            Icon::Left => line(&[(9.5, 3.0), (4.5, 8.0), (9.5, 13.0)]),
            Icon::Minus => line(&[(3.0, 8.0), (13.0, 8.0)]),
            Icon::Plus => {
                line(&[(3.0, 8.0), (13.0, 8.0)]);
                line(&[(8.0, 3.0), (8.0, 13.0)]);
            }
            Icon::Sliders => {
                line(&[(2.0, 5.0), (8.0, 5.0)]);
                line(&[(12.0, 5.0), (14.0, 5.0)]);
                line(&[(2.0, 11.0), (4.0, 11.0)]);
                line(&[(8.0, 11.0), (14.0, 11.0)]);
                for (px, py) in [(10.0, 5.0), (6.0, 11.0)] {
                    let (cx, cy) = at(px, py);
                    c.round_line(cx - 1.8, cy - 1.8, 3.6, 3.6, 1.8, 1.6, INK, 1.0);
                }
            }
        }
    }

    /// A row of choices with a highlight that slides between them. w = 0 fits the labels.
    fn segments(&mut self, c: &mut dyn Canvas, rec: bool, id: u32, right: f32, y: f32, w: f32, labels: &[&str], sel: usize, act: impl Fn(usize) -> Act) {
        let mut widths: Vec<f32> = labels.iter().map(|l| c.measure(l, Font::ui(13.0, 500)) + 18.0).collect();
        if w > 0.0 {
            widths.fill((w - 6.0) / labels.len() as f32);
        }
        let total: f32 = widths.iter().sum::<f32>() + 6.0;
        let left = right - total;
        c.round(left, y, total, 36.0, 11.0, WELL, 1.0);
        let at: f32 = widths[..sel].iter().sum();
        let hx = self.glide(id, at);
        let hw = self.glide(id + 1, widths[sel]);
        c.round(left + 3.0 + hx, y + 3.0, hw, 30.0, 8.0, LIT, 1.0);
        let mut x = left + 3.0;
        for (i, l) in labels.iter().enumerate() {
            let over = self.add(rec, [x, y + 3.0, widths[i], 30.0], act(i));
            c.label(l, Font::ui(13.0, 500), x + widths[i] / 2.0, y + 18.0, if i == sel || over { INK } else { DIM }, 1.0);
            x += widths[i];
        }
    }

    fn row(&mut self, c: &mut dyn Canvas, y: f32, name: &str, note: &str, first: bool) {
        if !first {
            c.rect(PAD, y, INNER, 1.0, Color::hex(0x1f1f23), 1.0);
        }
        if note.is_empty() {
            c.text(name, BODY, PAD, y + 22.0 + 4.55, Align::Left, INK, 1.0);
        } else {
            c.text(name, BODY, PAD, y + 18.0, Align::Left, INK, 1.0);
            c.text(note, SMALL, PAD, y + 34.0, Align::Left, DIM, 1.0);
        }
    }

    fn switch(&mut self, c: &mut dyn Canvas, rec: bool, y: f32, f: Flag) {
        let on = self.flag(f);
        let (x, y) = (RIGHT - 42.0, y + (ROW - 25.0) / 2.0);
        self.add(rec, [x, y, 42.0, 25.0], Act::Flip(f));
        // Each screensaver has its own switches, so they must not animate into each other.
        let k = self.glide(1000 + f as u32 * 16 + self.cfg.saver as u32, on as u8 as f32);
        c.round(x, y, 42.0, 25.0, 12.5, LIT.mix(self.accent(), k), 1.0);
        c.round(x + 3.0 + 17.0 * k, y + 3.0, 19.0, 19.0, 9.5, Color(1.0, 1.0, 1.0), 1.0);
    }

    fn track(&mut self, c: &mut dyn Canvas, rec: bool, y: f32, s: Slide) {
        let v = (*self.slider(s) - 0.05) / 0.95;
        let (x, w, cy) = (RIGHT - 170.0, 170.0, y + ROW / 2.0);
        // The knob stays inside the track, so the usable width is a little shorter.
        self.add(rec, [x + 9.0, cy - 13.0, w - 18.0, 26.0], Act::Slide(s));
        let k = x + 9.0 + v * (w - 18.0);
        if s == Slide::Hue {
            // Every colour in turn, so the knob points at the one it gives.
            let n = 34;
            for i in 0..n {
                let q = i as f32 / (n - 1) as f32;
                c.round(x + (w - 5.0) * q, cy - 2.5, 5.0, 5.0, 2.5, Color::hex(hue_color(0.05 + 0.95 * q)), 1.0);
            }
        } else {
            c.round(x, cy - 2.0, w, 4.0, 2.0, LIT, 1.0);
            c.round(x, cy - 2.0, k - x, 4.0, 2.0, self.accent(), 1.0);
        }
        c.round(k - 9.0, cy - 9.0, 18.0, 18.0, 9.0, Color(1.0, 1.0, 1.0), 1.0);
    }

    fn dots(&mut self, c: &mut dyn Canvas, rec: bool, y: f32, colors: &[u32], sel: usize, pick: Pick) {
        let mut x = RIGHT - (colors.len() as f32 * 33.0 - 11.0);
        for (i, v) in colors.iter().enumerate() {
            let y = y + 11.0;
            self.add(rec, [x, y, 22.0, 22.0], Act::Choose(pick, i));
            c.round(x, y, 22.0, 22.0, 11.0, Color::hex(*v), 1.0);
            if i == sel {
                c.round_line(x - 3.0, y - 3.0, 28.0, 28.0, 14.0, 2.0, INK, 1.0);
            }
            x += 33.0;
        }
    }

    fn draw_panel(&mut self, c: &mut dyn Canvas, rec: bool, w: f32, h: f32) {
        // The panel keeps its full width while the island is still growing around it.
        let left = (w - PANEL) / 2.0;
        let fonts = View::Fonts(!matches!(self.view, View::Fonts(false)));
        for v in [View::Main, View::Options, View::Settings, fonts, View::Motions] {
            let a = self.views[v.index()];
            let rec = rec && v == self.view;
            if a <= 0.0 && !rec {
                continue;
            }
            let k = (1.0 - a).powi(3) * if v == View::Main { -26.0 } else { 26.0 };
            let scroll = if v == self.view { self.scroll } else { 0.0 };
            c.push_look(left + if self.calm { 0.0 } else { k }, -scroll, 1.0, 0.0, a);
            self.org = (left, -scroll);
            match v {
                View::Main => self.draw_main(c, rec),
                View::Options => self.draw_options(c, rec),
                View::Settings => self.draw_settings(c, rec),
                View::Fonts(saver) => self.draw_fonts(c, rec, saver, h),
                View::Motions => self.draw_motions(c, rec),
            }
            c.pop();
        }
        if self.scroll_max > 1.0 && self.open {
            let full = h + self.scroll_max;
            let bar = ((h - 40.0) * h / full).max(24.0);
            c.round(w - 7.0, 20.0 + (h - 40.0 - bar) * self.scroll / self.scroll_max, 3.0, bar, 1.5, LIT, 1.0);
        }
        self.org = (0.0, 0.0);
    }

    fn tick_for(&self) -> (f64, f32) {
        (self.t, ((self.t - self.pictured) as f32).clamp(0.0, 0.1))
    }

    fn draw_main(&mut self, c: &mut dyn Canvas, rec: bool) {
        let title = if self.on { "Keeping your screen on" } else { "Your screen can sleep" };
        let sub = match (self.on, self.end, self.cfg.minutes()) {
            (true, Some(_), _) => format!("{} left", hms(self.seconds())),
            (true, None, _) => format!("{} so far", hms(self.seconds())),
            (_, _, 0) => "Will run until you stop it".into(),
            (_, _, m) => format!("Will run for {}", span(m as i64)),
        };
        c.text(title, Font::ui(16.0, 600), 78.0, 39.0, Align::Left, INK, 1.0);
        c.text(&sub, BODY, 78.0, 58.0, Align::Left, DIM, 1.0);
        self.round_icon(c, rec, RIGHT - 30.0, 27.0, Icon::Sliders, Act::Settings);

        let sel = DURATIONS.iter().position(|d| *d == self.cfg.duration).unwrap_or(4);
        self.segments(c, rec, 1, RIGHT, 80.0, INNER, &["∞", "30 min", "1 h", "2 h", "Custom"], sel, |i| Act::Duration(DURATIONS[i]));
        let mut y = 116.0;
        if self.cfg.duration < 0 {
            y += 10.0;
            self.round_icon(c, rec, PAD, y, Icon::Minus, Act::Less);
            c.label(&span(self.cfg.custom as i64), BOLD, PANEL / 2.0, y + 15.0, INK, 1.0);
            self.round_icon(c, rec, RIGHT - 30.0, y, Icon::Plus, Act::More);
            y += 30.0;
        }
        y += 12.0;
        let big = Font::ui(15.0, 600);
        if self.on {
            self.button(c, rec, [PAD, y, INNER, 46.0], "Stop", big, WELL2, LIT, INK, Act::Stop);
        } else {
            self.button(c, rec, [PAD, y, INNER, 46.0], "Keep me awake", big, self.accent(), self.accent().mix(WHITE, 0.2), ON_AMBER, Act::Start);
        }
        if self.warns() {
            c.label("A policy on this PC may still lock your screen", SMALL, PANEL / 2.0, y + 62.0, DIM, 1.0);
            y += 22.0;
        }
        y += 66.0;
        c.text("Screensaver", BOLD, PAD, y + 13.0, Align::Left, INK, 1.0);
        let when = if self.cfg.idle > 0 { format!("Starts after {} away", span(self.cfg.idle as i64)) } else { "Starts only when you ask".into() };
        c.text(&when, BODY, RIGHT, y + 13.0, Align::Right, DIM, 1.0);
        y += 27.0;
        let (t, dt) = self.tick_for();
        for k in SaverKind::ALL {
            let x = PAD + (k as usize % 3) as f32 * 118.0;
            let y = y + (k as usize / 3) as f32 * THUMB;
            let over = self.add(rec, [x, y, 108.0, 91.0], Act::Saver(k));
            c.push(x, y, 108.0, 66.0, 12.0);
            self.thumbs[k as usize].frame(c, &Tick { cfg: &self.cfg, now: &self.now, t, dt, calm: self.calm });
            c.pop();
            let sel = self.cfg.saver == k;
            if sel {
                c.round_line(x - 3.0, y - 3.0, 114.0, 72.0, 15.0, 2.0, self.accent(), 1.0);
            } else {
                c.round_line(x + 0.5, y + 0.5, 107.0, 65.0, 11.5, 1.0, if over { DIM } else { EDGE }, 1.0);
            }
            c.label(k.name(), Font::ui(13.0, 500), x + 54.0, y + 82.0, if sel || over { INK } else { DIM }, 1.0);
        }
        y += 105.0 + LINES * THUMB;
        let name = format!("{} options", self.cfg.saver.name());
        self.button(c, rec, [PAD, y, 167.0, 36.0], &name, BOLD, WELL, WELL2, INK, Act::Options);
        self.button(c, rec, [PAD + 177.0, y, 167.0, 36.0], "Start now", BOLD, WELL, WELL2, INK, Act::SaverNow);
    }

    fn head(&mut self, c: &mut dyn Canvas, rec: bool, title: &str) {
        self.round_icon(c, rec, PAD, PAD, Icon::Left, Act::Back);
        c.text(title, Font::ui(16.0, 600), PAD + 42.0, PAD + 15.0 + 5.6, Align::Left, INK, 1.0);
    }

    fn draw_options(&mut self, c: &mut dyn Canvas, rec: bool) {
        let kind = self.cfg.saver;
        self.head(c, rec, kind.name());
        let (t, dt) = self.tick_for();
        c.push(PAD, 66.0, INNER, 158.0, 16.0);
        if let Some(p) = &mut self.preview {
            p.frame(c, &Tick { cfg: &self.cfg, now: &self.now, t, dt, calm: self.calm });
        }
        c.pop();
        c.round_line(PAD + 0.5, 66.5, INNER - 1.0, 157.0, 15.5, 1.0, EDGE, 1.0);
        let mut y = 232.0;
        if self.blank() {
            c.text("Nothing is turned on, so the screen will stay black.", BODY, PAD, y + 20.0, Align::Left, self.accent(), 1.0);
            y += 32.0;
        }

        self.row(c, y, "Message", "", true);
        let fx = PAD + c.measure("Message", BODY) + 16.0;
        let field = [fx, y + 6.0, RIGHT - fx, 32.0];
        self.add(rec, field, Act::Message);
        c.round(field[0], field[1], field[2], field[3], 9.0, WELL, 1.0);
        if rec {
            self.field = Some([field[0] + self.org.0, field[1] + self.org.1, field[2], field[3]]);
        }
        if !self.editing {
            let m = self.cfg.words().message.clone();
            let (s, ink) = if m.is_empty() { ("No message", Color::hex(0x8a8a91)) } else { (m.as_str(), INK) };
            c.push(field[0] + 10.0, field[1], field[2] - 20.0, field[3], 0.0);
            c.text(s, BODY, 1.0, 16.0 + 4.55, Align::Left, ink, 1.0);
            c.pop();
        }
        y += ROW;
        self.row(c, y, "Clock", "", false);
        self.switch(c, rec, y, Flag::Clock);
        y += ROW;

        // Hours and seconds mean nothing without a clock.
        let clock = self.cfg.words().clock;
        let id = 200 + kind as u32 * 2;
        c.push_look(0.0, 0.0, 1.0, 0.0, if clock { 1.0 } else { 0.38 });
        self.row(c, y, "Hours", "", false);
        let sel = !self.cfg.words().h24 as usize;
        self.segments(c, rec && clock, id, RIGHT, y + 4.0, 0.0, &["24-hour", "12-hour"], sel, |i| Act::Choose(Pick::Hours, i));
        y += ROW;
        self.row(c, y, "Seconds", "", false);
        self.switch(c, rec && clock, y, Flag::Seconds);
        c.pop();
        y += ROW;
        self.row(c, y, "Date", "", false);
        self.switch(c, rec, y, Flag::Date);
        y += ROW;
        if self.now.battery.is_some() {
            self.row(c, y, "Battery", "", false);
            self.switch(c, rec, y, Flag::Battery);
            y += ROW;
        }
        let note = if kind == SaverKind::Matrix { "For the message and date" } else { "" };
        self.row(c, y, "Font", note, false);
        self.font_button(c, rec, y, true);
        y += ROW;

        match kind {
            SaverKind::Matrix => {
                self.row(c, y, "Colour", "", false);
                self.dots(c, rec, y, &MATRIX_COLORS, self.cfg.matrix_color, Pick::MatrixColor);
                y += ROW;
                self.row(c, y, "Characters", "", false);
                self.segments(c, rec, 60, RIGHT, y + 4.0, 0.0, &["Kana", "Latin", "Binary"], self.cfg.glyphs, |i| Act::Choose(Pick::Glyphs, i));
                y += ROW;
                self.row(c, y, "Speed", "", false);
                self.track(c, rec, y, Slide::MatrixSpeed);
                y += ROW;
                self.row(c, y, "Density", "", false);
                self.track(c, rec, y, Slide::Density);
            }
            SaverKind::Drift => {
                self.row(c, y, "Weight", "", false);
                self.segments(c, rec, 64, RIGHT, y + 4.0, 0.0, &["Thin", "Regular", "Bold"], self.cfg.weight, |i| Act::Choose(Pick::Weight, i));
                y += ROW;
                self.row(c, y, "Colour", "", false);
                self.dots(c, rec, y, &DRIFT_COLORS, self.cfg.drift_color, Pick::DriftColor);
                y += ROW;
                self.row(c, y, "Brightness", "", false);
                self.track(c, rec, y, Slide::DriftBright);
            }
            SaverKind::Aurora => {
                self.row(c, y, "Palette", "", false);
                self.segments(c, rec, 68, RIGHT, y + 4.0, 0.0, &["Boreal", "Ember", "Tide"], self.cfg.palette, |i| Act::Choose(Pick::Palette, i));
                y += ROW;
                self.row(c, y, "Speed", "", false);
                self.track(c, rec, y, Slide::AuroraSpeed);
                y += ROW;
                self.row(c, y, "Brightness", "", false);
                self.track(c, rec, y, Slide::AuroraBright);
            }
            _ => {
                let amount = match kind {
                    SaverKind::Spring => "Petals",
                    SaverKind::Summer => "Gulls and fireflies",
                    SaverKind::Fall => "Leaves",
                    SaverKind::LastLight => "Stars and galaxies",
                    SaverKind::PixelTown => "People",
                    SaverKind::BlockWorld => "People and animals",
                    _ => "Snow",
                };
                for (name, s) in [("Speed", Slide::SceneSpeed), (amount, Slide::SceneAmount), ("Brightness", Slide::SceneBright)] {
                    self.row(c, y, name, "", false);
                    self.track(c, rec, y, s);
                    y += ROW;
                }
            }
        }
    }

    /// Shows the font in use, in that font, and opens the list.
    fn font_button(&mut self, c: &mut dyn Canvas, rec: bool, y: f32, saver: bool) {
        let name = self.font_name(saver).clone();
        let face = c.family(&name);
        // A font that was removed from the PC falls back to the usual one.
        let label = if face.is_some() { name.as_str() } else { "Standard" };
        self.list_button(c, rec, y, label, face.unwrap_or(Face::Text), Act::Fonts(saver));
    }

    /// Shows a choice that is made on a page of its own.
    fn list_button(&mut self, c: &mut dyn Canvas, rec: bool, y: f32, label: &str, face: Face, act: Act) {
        let r = [RIGHT - 190.0, y + 6.0, 190.0, 32.0];
        let over = self.add(rec, r, act);
        c.round(r[0], r[1], r[2], r[3], 9.0, if over { WELL2 } else { WELL }, 1.0);
        c.push(r[0] + 10.0, r[1], r[2] - 36.0, r[3], 0.0);
        c.text(label, Font::new(face, 13.0, 400), 1.0, 16.0 + 4.55, Align::Left, INK, 1.0);
        c.pop();
        let (x, cy) = (RIGHT - 16.0, r[1] + 16.0);
        c.line(&[(x - 2.0, cy - 4.0), (x + 2.0, cy), (x - 2.0, cy + 4.0)], 1.6, DIM, 1.0);
    }

    /// Every installed font, each written in itself. Only the visible ones are drawn.
    fn draw_fonts(&mut self, c: &mut dyn Canvas, rec: bool, saver: bool, h: f32) {
        let title = if saver { format!("{} font", self.cfg.saver.name()) } else { "Island font".into() };
        self.head(c, rec, &title);
        let chosen = self.font_name(saver).clone();
        let fonts = std::mem::take(&mut self.fonts);
        let sel = fonts.iter().position(|f| *f == chosen).map_or(0, |i| i + 1);
        let accent = self.accent();
        for i in 0..=fonts.len() {
            let y = 66.0 + i as f32 * LINE;
            let over = self.add(rec, [PAD, y, INNER, LINE - 2.0], Act::Font(i));
            let at = y + self.org.1;
            if at < -LINE || at > h {
                continue;
            }
            if over || i == sel {
                c.round(PAD, y, INNER, LINE - 2.0, 10.0, if over { WELL2 } else { WELL }, 1.0);
            }
            let (name, face) = if i == 0 { ("Standard", Face::Display) } else { (fonts[i - 1].as_str(), c.family(&fonts[i - 1]).unwrap_or(Face::Text)) };
            c.push(PAD + 12.0, y, INNER - 52.0, LINE - 2.0, 0.0);
            c.text(name, Font::new(face, 15.0, 400), 1.0, 23.2, Align::Left, if i == sel { accent } else { INK }, 1.0);
            c.pop();
            if i == sel {
                let (x, cy) = (RIGHT - 24.0, y + 18.0);
                c.line(&[(x - 5.0, cy), (x - 1.5, cy + 3.8), (x + 6.0, cy - 4.5)], 2.0, accent, 1.0);
            }
        }
        self.fonts = fonts;
    }

    fn draw_motions(&mut self, c: &mut dyn Canvas, rec: bool) {
        self.head(c, rec, "Idle animation");
        let accent = self.accent();
        // The island as it will look, playing over and over.
        let motion = self.motion();
        let still = self.calm || motion == Motion::Off;
        let long = if motion == Motion::Ooze { LAP } else { PLAY };
        let age = if still { 0.0 } else { (self.t - self.shown).rem_euclid(long + 1.4) };
        let k = if age < PLAY { veil(age) } else { 0.0 };
        let (rw, rh) = (84.0, 30.0);
        let (to, hush) = match motion {
            Motion::Scene(_) => (STAGE, 1.0 - k),
            Motion::Breathe => ((30.0, 30.0), 1.0 - k),
            _ => ((rw, rh), 1.0),
        };
        let (w, h) = (rw + (to.0 - rw) * k, rh + (to.1 - rh) * k);
        c.round(PAD, 66.0, INNER, 68.0, 16.0, WELL2, 1.0);
        let (x, y) = (PANEL / 2.0 - w / 2.0, 100.0 - h / 2.0);
        let gooey = motion == Motion::Ooze && !still && age < LAP;
        if gooey {
            let goo = Goo { room: (INNER, 68.0), pill: (rw, rh), top: (19.0, 19.0), size: 0.62, back: false, turn: 0 };
            c.push(PAD, 66.0, INNER, 68.0, 16.0);
            self.draw_goo(c, &goo.shape(age, Duck::default()), 0.7 * goo_sheen(age, LAP), |_, c| {
                c.text("1 h", MINI, 40.0, 15.0 + MINI.size * CAP / 2.0, Align::Left, accent, 1.0);
            });
            c.pop();
        } else {
            c.round(x, y, w, h, h / 2.0, BLACK, 1.0);
        }
        if hush > 0.0 && !gooey {
            c.push_look(x + (w - rw) / 2.0, 85.0, 1.0, 0.0, hush);
            let (at, open) = if motion == Motion::Look { gaze(age) } else { ((0.0, 0.0), 1.0) };
            // The eye itself cannot fade, so it shrinks.
            if hush > 0.05 {
                c.eye(20.0, 15.0, 0.8 * hush, open, at, accent);
            }
            c.text("1 h", MINI, 40.0, 15.0 + MINI.size * CAP / 2.0, Align::Left, accent, 1.0);
            c.pop();
        }
        if let (Motion::Scene(s), true) = (motion, k > 0.0) {
            c.push(x, y, w, h, h / 2.0);
            self.draw_scene(c, s, (w - STAGE.0) / 2.0, (h - STAGE.1) / 2.0, k);
            c.pop();
        }
        for (i, m) in Motion::all().enumerate() {
            let y = 146.0 + i as f32 * LINE;
            let over = self.add(rec, [PAD, y, INNER, LINE - 2.0], Act::Motion(m));
            let sel = self.cfg.motion == m;
            if over || sel {
                c.round(PAD, y, INNER, LINE - 2.0, 10.0, if over { WELL2 } else { WELL }, 1.0);
            }
            c.text(m.name(), Font::ui(14.0, 400), PAD + 13.0, y + 22.9, Align::Left, if sel { accent } else { INK }, 1.0);
            if sel {
                let (x, cy) = (RIGHT - 24.0, y + 18.0);
                c.line(&[(x - 5.0, cy), (x - 1.5, cy + 3.8), (x + 6.0, cy - 4.5)], 2.0, accent, 1.0);
            }
        }
    }

    fn draw_settings(&mut self, c: &mut dyn Canvas, rec: bool) {
        self.head(c, rec, "Settings");
        let mut y = 66.0;
        self.row(c, y, "Screensaver after", "", true);
        let sel = IDLE_CHOICES.iter().position(|i| *i == self.cfg.idle).unwrap_or(1);
        self.segments(c, rec, 72, RIGHT, y + 4.0, 0.0, &["1 min", "5", "10", "30", "Never"], sel, |i| Act::Choose(Pick::Idle, i));
        y += ROW;
        self.row(c, y, "Island font", "", false);
        self.font_button(c, rec, y, false);
        y += ROW;
        self.row(c, y, "Colour", "", false);
        let sel = COLORS.iter().position(|v| *v == self.cfg.color && !self.cfg.match_behind).unwrap_or(COLORS.len());
        self.dots(c, rec, y, &COLORS, sel, Pick::Color);
        y += ROW;
        self.row(c, y, "Any colour", "", false);
        self.track(c, rec, y, Slide::Hue);
        y += ROW;
        self.row(c, y, "Match what is behind", "The colour follows the window under it", false);
        self.switch(c, rec, y, Flag::Behind);
        y += ROW;
        self.row(c, y, "Idle animation", "", false);
        let label = if self.cfg.motion == Motion::Match { format!("Match: {}", self.cfg.saver.name()) } else { self.cfg.motion.name().into() };
        self.list_button(c, rec, y, &label, Face::Text, Act::Motions);
        y += ROW;
        self.row(c, y, "Walking speed", "After you drag it aside", false);
        self.track(c, rec, y, Slide::Walk);
        for (f, name, note) in [
            (Flag::Dim, "Dim when still", "Protects OLED screens"),
            (Flag::Hide, "Hide when still", "Touch the top edge to bring it back"),
            (Flag::Way, "Make way for the mouse", "Experimental. The top edge brings it back"),
            (Flag::Boot, "Start with Windows", ""),
            (Flag::Verbose, "Detailed log", "Turn on before reproducing a problem"),
        ] {
            y += ROW;
            self.row(c, y, name, note, false);
            self.switch(c, rec, y, f);
        }
        y += ROW + 14.0;
        self.button(c, rec, [PAD, y, 167.0, 36.0], "Open log folder", BOLD, WELL, WELL2, INK, Act::Logs);
        self.button(c, rec, [PAD + 177.0, y, 167.0, 36.0], "Quit Wakeisle", BOLD, WELL, WELL2, INK, Act::Quit);
        c.label(concat!("Version ", env!("CARGO_PKG_VERSION")), SMALL, PANEL / 2.0, y + 57.0, DIM, 1.0);
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Down,
    Left,
    Minus,
    Plus,
    Sliders,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Next,
    Back,
    Left,
    Right,
    Press,
    Escape,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::fake::Fake;
    use crate::savers::Battery;

    struct Rig {
        i: Island,
        c: Fake,
        over: bool,
    }
    impl Rig {
        fn new() -> Self {
            let mut i = Island::new(Config::default(), false, false, 4);
            i.now = Now { h: 9, m: 41, s: 0, date: "Monday 21 December".into(), battery: Some(Battery { percent: 82, charging: false }) };
            i.set_room(1280.0, 672.0);
            let mut r = Rig { i, c: Fake::new(1280.0, 672.0), over: false };
            r.run(1.0);
            r
        }
        fn run(&mut self, secs: f64) {
            let end = self.i.t + secs;
            while self.i.t < end {
                self.i.t += 0.016;
                self.i.tick();
                if self.i.dirty {
                    self.i.retarget(&mut self.c);
                }
                self.i.step(0.016);
                self.i.draw(&mut self.c);
                assert_eq!(self.c.depth, 0, "unbalanced push and pop");
            }
        }
        fn find(&self, a: Act) -> (f32, f32) {
            let w = self.i.widgets.iter().find(|w| w.act == a).unwrap_or_else(|| panic!("{a:?} is not on screen"));
            (w.rect[0] + w.rect[2] / 2.0, w.rect[1] + w.rect[3] / 2.0)
        }
        fn click(&mut self, a: Act) {
            let p = self.find(a);
            self.i.pointer_down(p, p.0);
            self.i.pointer_up(p);
            self.run(0.6);
        }
        fn hover(&mut self) {
            self.i.pointer_move((20.0, 15.0), 640.0);
            self.run(0.8);
        }
        fn fx(&mut self) -> Vec<Fx> {
            std::mem::take(&mut self.i.fx)
        }
    }

    #[test]
    fn one_click_keeps_awake_and_one_click_stops() {
        let mut r = Rig::new();
        r.hover();
        r.click(Act::Start);
        assert!(r.i.on);
        assert_eq!(r.fx(), [Fx::Awake]);
        r.run(2.0);
        r.i.pointer_leave();
        r.run(8.0);
        assert!(r.i.on, "leaving the pill must not stop it");
        assert_eq!(r.i.mode(), Mode::RestOn);
        assert_eq!(r.i.a.to, 0.45, "the pill should dim to protect the screen");
        r.hover();
        r.click(Act::Stop);
        assert_eq!(r.fx(), [Fx::Asleep("button")]);
    }

    #[test]
    fn the_resting_island_plays_and_moves() {
        for motion in Motion::all() {
            for on in [true, false] {
                let mut r = Rig::new();
                r.i.cfg.motion = motion;
                r.i.rest();
                if on {
                    r.i.start();
                }
                r.run(EVERY - 1.5);
                assert!(!r.i.live(), "it must be still until then");
                // Look between two animations, not during one.
                r.run(20.0);
                let (mut spots, mut wide, mut out) = (vec![], 0f32, 0);
                for _ in 0..HEIGHTS.len() {
                    for _ in 0..EVERY as usize {
                        r.run(1.0);
                        wide = wide.max(r.i.w.x);
                        out += r.i.loose() as i32;
                    }
                    assert_eq!(r.i.cx.x, 640.0, "{motion:?} left the centre");
                    spots.push((r.i.ex.x as i32, (r.i.y.x * 2.0) as i32));
                }
                r.run(8.0);
                // The open eye crosses to the other side every time, and lights no place twice in ten.
                // The closed one always has the same space on both sides.
                assert!(spots.windows(2).all(|s| if on { (s[0].0 - s[1].0).abs() >= 19 } else { s[0].0 == 23 }), "{motion:?} stayed at {spots:?}");
                let mut once = spots.clone();
                once.sort_unstable();
                once.dedup();
                assert_eq!(once.len(), spots.len(), "{motion:?} came back too soon: {spots:?}");
                assert_eq!(out > 40, motion == Motion::Ooze, "{motion:?} was out for {out}s");
                assert_eq!(r.i.glow.x, 0.0, "the ring of light would stay around the island");
                assert_eq!(wide > 150.0, matches!(motion, Motion::Match | Motion::Scene(_)), "{motion:?} grew to {wide}");
                assert_eq!(r.i.a.x, 0.45, "it should be dim again afterwards");
                assert!(!r.i.live() && r.i.scene.is_none());
            }
        }
    }

    #[test]
    fn touching_the_island_ends_its_animation() {
        let mut r = Rig::new();
        r.run(EVERY + 1.0);
        assert!(r.i.loose());
        assert!(!r.i.at_home(20.0, 5.0) && r.i.at_home(640.0, 5.0));
        r.i.recall();
        r.run(0.1);
        assert!(!r.i.loose());
        let f = r.i.frame();
        assert!((f[0] + f[2] / 2.0 - 640.0).abs() < 0.01, "it must be back in the centre at once");
        r.hover();
        assert!(r.i.play.is_none());
        r.click(Act::Start);
        assert!(r.i.on);
    }

    /// Moves the mouse there and leaves it, with the messages Windows would send: it tells the
    /// window when the mouse is on it, also when the window moves under a mouse that lies still, and
    /// when it is no longer there.
    fn mouse(r: &mut Rig, x: f32, y: f32, secs: f64) {
        let end = r.i.t + secs;
        let mut last = None;
        while r.i.t < end {
            let f = r.i.frame();
            let on = !r.i.loose() && inside(&f, (x, y));
            if on && last != Some(f) {
                r.i.touch((x - f[0], y - f[1]), x);
            } else if r.over && !on {
                r.i.pointer_leave();
            }
            last = Some(f);
            r.over = on;
            if r.i.watching() {
                r.i.watch(x, y);
            }
            r.run(0.01);
        }
    }

    #[test]
    fn called_back_it_stays_for_the_mouse() {
        for on in [false, true] {
            let mut r = Rig::new();
            r.i.cfg.make_way = true;
            if on {
                r.i.start();
            }
            r.run(8.0);
            mouse(&mut r, 640.0, 25.0, 0.6);
            assert!(r.i.loose());
            mouse(&mut r, 640.0, 0.0, 3.0);
            assert!(r.i.hover, "it left although the mouse still waits above it");
            for y in [4.0, 8.0, 12.0, 20.0, 30.0] {
                mouse(&mut r, 640.0, y, 0.15);
                assert!(r.i.hover && !r.i.loose(), "it fled from the mouse it came for, at {y}");
            }
            mouse(&mut r, 640.0, 30.0, 3.0);
            // Up to the edge and down again.
            mouse(&mut r, 640.0, 3.0, 1.0);
            mouse(&mut r, 640.0, 30.0, 1.0);
            assert!(r.i.hover && !r.i.loose());
        }
    }

    #[test]
    fn it_makes_way_for_the_mouse() {
        for on in [false, true] {
            for calm in [false, true] {
                let mut r = Rig::new();
                r.i.cfg.make_way = true;
                r.i.calm = calm;
                if on {
                    r.i.start();
                }
                r.run(12.0);
                r.fx();
                mouse(&mut r, 640.0, 25.0, 0.02);
                assert!(r.i.loose(), "clicks must pass through at once");
                mouse(&mut r, 640.0, 25.0, 0.6);
                let f = r.i.frame();
                assert!(f[1] + f[3] < 12.0 && !r.i.hover, "it is still in the way: {f:?}");
                // It holds still beside a mouse that does.
                mouse(&mut r, 640.0, 25.0, 5.0);
                assert!(r.i.loose() && !r.i.step(0.016) && !r.i.live());
                assert_eq!(r.i.melt().unwrap().1, 0.0, "its light would stay in one place");
                // Bumping into the edge does not call it.
                mouse(&mut r, 640.0, 0.0, 0.15);
                mouse(&mut r, 645.0, 20.0, 0.5);
                assert!(r.i.loose() && !r.i.hover);
                // It returns when the mouse has gone.
                mouse(&mut r, 640.0, 300.0, 3.0);
                assert!(!r.i.loose() && !r.i.watching() && !r.i.hover);
                assert_eq!((r.i.on, r.i.w.x, r.i.h.x), (on, r.i.w.to, 30.0));
                r.run(4.0);
                assert_eq!(r.i.a.x, 0.45, "it should be dim again");
                assert_eq!(r.fx(), []);
            }
        }
    }

    #[test]
    fn the_edge_calls_it_back() {
        for hide in [false, true] {
            let mut r = Rig::new();
            r.i.cfg.hide = hide;
            r.i.cfg.make_way = true;
            r.i.rest();
            r.run(8.0);
            if !hide {
                mouse(&mut r, 640.0, 25.0, 0.5);
            }
            mouse(&mut r, 640.0, 1.0, 1.5);
            assert_eq!(r.i.mode(), Mode::HoverOff, "it waits for the mouse above it");
            mouse(&mut r, 640.0, 30.0, 0.5);
            r.click(Act::Start);
            assert!(r.i.on);
            // Called, but the mouse goes elsewhere.
            mouse(&mut r, 640.0, 300.0, 8.0);
            if !hide {
                mouse(&mut r, 640.0, 25.0, 0.5);
            }
            mouse(&mut r, 640.0, 1.0, 1.0);
            assert_eq!(r.i.mode(), Mode::HoverOn);
            mouse(&mut r, 100.0, 200.0, 1.0);
            assert_eq!(r.i.mode(), Mode::RestOn);
        }
    }

    #[test]
    fn it_also_makes_way_during_its_animation() {
        for (motion, on) in [Motion::Ooze, Motion::Breathe, Motion::Scene(SaverKind::Fall)].into_iter().flat_map(|m| [(m, false), (m, true)]) {
            let mut r = Rig::new();
            r.i.cfg.motion = motion;
            r.i.cfg.make_way = true;
            if on {
                r.i.start();
            }
            r.run(EVERY + 1.5);
            assert!(r.i.play.is_some());
            mouse(&mut r, 640.0, 25.0, 0.7);
            let f = r.i.frame();
            assert!(r.i.loose() && !r.i.hover && f[1] + f[3] < 14.0, "{motion:?} is in the way: {f:?}");
            mouse(&mut r, 640.0, 25.0, 8.0);
            mouse(&mut r, 640.0, 300.0, 3.0);
            assert!(!r.i.loose() && r.i.play.is_none());
        }
    }

    /// Films it above the tabs of a browser while the mouse follows a path: time, place, and whether
    /// its button is down.
    fn shoot(name: &str, mut r: Rig, path: &[(f32, f32, f32, bool)]) {
        use crate::paint::Paint;
        let (mut down, mut grip) = (false, (0.0, 0.0));
        for n in 0..(path.last().unwrap().0 * 30.0) as usize {
            let t = n as f32 / 30.0;
            let i = path.iter().rposition(|p| p.0 <= t).unwrap().min(path.len() - 2);
            let (a, b) = (path[i], path[i + 1]);
            let u = smooth((t - a.0) / (b.0 - a.0));
            let (x, y) = (a.1 + (b.1 - a.1) * u, a.2 + (b.2 - a.2) * u);
            if a.3 {
                if !down {
                    let f = r.i.frame();
                    grip = (x - f[0], y - f[1]);
                    r.i.pointer_down(grip, x);
                }
                r.i.pointer_move(grip, x);
                r.run(1.0 / 30.0);
            } else {
                if down {
                    r.i.pointer_up(grip);
                    r.over = true;
                }
                mouse(&mut r, x, y, 1.0 / 30.0);
            }
            down = a.3;
            let mut p = Paint::new(1280, 240, 2.0);
            p.rect(0.0, 0.0, 640.0, 120.0, Color::hex(0xdfe3ea), 1.0);
            for tab in 0..6 {
                let x = tab as f32 * 116.0 - 14.0 + 38.0;
                p.round(x, 5.0, 112.0, 40.0, 8.0, WHITE, 1.0);
                let c = x + 96.0;
                p.line(&[(c - 4.0, 20.0), (c + 4.0, 28.0)], 1.4, BLACK, 0.8);
                p.line(&[(c + 4.0, 20.0), (c - 4.0, 28.0)], 1.4, BLACK, 0.8);
            }
            p.rect(0.0, 38.0, 640.0, 82.0, WHITE, 1.0);
            let f = r.i.frame();
            // The painter has no transparent window, so it shows the island undimmed.
            p.push_look(f[0] - 320.0, f[1], 1.0, 0.0, 1.0);
            r.i.draw(&mut p);
            p.pop();
            p.round(x - 322.5, y - 2.5, 5.0, 5.0, 2.5, Color::hex(0xe0245e), 1.0);
            p.save(&format!("film-{name}-{n:04}"));
        }
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn way_film() {
        let mut r = Rig::new();
        r.i.cfg.make_way = true;
        r.i.start();
        r.run(6.0);
        let up = [
            (0.0, 760.0, 90.0),
            (0.6, 648.0, 26.0),
            (1.8, 648.0, 26.0),
            (2.2, 640.0, 0.0),
            (3.8, 640.0, 0.0),
            (4.8, 640.0, 32.0),
            (5.8, 640.0, 32.0),
            (6.2, 700.0, 90.0),
            (8.0, 700.0, 90.0),
        ];
        shoot("way", r, &up.map(|(t, x, y)| (t, x, y, false)));
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn behind_film() {
        use crate::paint::Paint;
        let mut r = Rig::new();
        r.i.cfg.match_behind = true;
        r.i.start();
        r.run(8.0);
        let pages = [0xffffffu32, 0x1e3a8a, 0x166534, 0xf97316, 0xb91c1c, 0x7c3aed, 0x202124, 0xeab308];
        for n in 0..pages.len() * 54 {
            let page = pages[n / 54];
            if n % 15 == 0 && r.i.can_look() {
                r.i.behind(std::iter::repeat_n(page, 100));
            }
            r.run(1.0 / 30.0);
            let mut p = Paint::new(960, 240, 4.0);
            p.rect(0.0, 0.0, 240.0, 60.0, Color::hex(page), 1.0);
            let f = r.i.frame();
            p.push_look(f[0] - 520.0, f[1], 1.0, 0.0, 1.0);
            r.i.draw(&mut p);
            p.pop();
            p.save(&format!("film-behind-{n:04}"));
        }
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn drag_film() {
        for on in [true, false] {
            let mut r = Rig::new();
            if on {
                r.i.start();
            }
            r.run(6.0);
            let path = [
                (0.0, 700.0, 90.0, false),
                (0.5, 625.0, 30.0, false),
                (1.2, 625.0, 30.0, true),
                (2.0, 400.0, 30.0, true),
                (2.2, 400.0, 30.0, false),
                (2.8, 636.0, 24.0, false),
                (4.2, 636.0, 24.0, false),
                (4.8, 660.0, 112.0, false),
                (17.0, 660.0, 112.0, false),
            ];
            shoot(if on { "drag" } else { "drag-asleep" }, r, &path);
        }
    }

    #[test]
    fn it_stays_in_place_unless_asked_to_make_way() {
        let mut r = Rig::new();
        assert!(!r.i.cfg.make_way, "it is an experiment");
        r.run(12.0);
        mouse(&mut r, 640.0, 25.0, 1.0);
        assert_eq!(r.i.mode(), Mode::HoverOff);
    }

    #[test]
    fn awake_it_makes_way_whatever_it_says() {
        let clear = |r: &Rig, when: &str| {
            let f = r.i.frame();
            assert!(r.i.on && r.i.loose() && !r.i.hover && f[1] + f[3] < 12.0, "in the way {when}: {f:?}");
        };
        // Switched on with the mouse, which then goes for a tab nearby.
        let mut r = Rig::new();
        r.i.cfg.make_way = true;
        r.run(5.0);
        mouse(&mut r, 640.0, 25.0, 0.5);
        mouse(&mut r, 640.0, 1.0, 1.0);
        mouse(&mut r, 640.0, 30.0, 0.3);
        r.click(Act::Start);
        // Who just used it and comes right back wants more of it.
        mouse(&mut r, 640.0, 300.0, 0.5);
        mouse(&mut r, 640.0, 25.0, 0.5);
        assert!(r.i.hover);
        mouse(&mut r, 640.0, 300.0, 3.0);
        mouse(&mut r, 640.0, 25.0, 0.6);
        clear(&r, "right after the start");
        // The text grows from "On" to minutes and hours meanwhile.
        for _ in 0..3 {
            mouse(&mut r, 640.0, 25.0, 65.0);
            clear(&r, "when the minute changes");
        }
        r.i.t += 3600.0;
        mouse(&mut r, 640.0, 25.0, 1.0);
        clear(&r, "after an hour");
        mouse(&mut r, 640.0, 300.0, 3.0);
        assert!(!r.i.loose() && r.i.mode() == Mode::RestOn);
        // At either end of the wide island.
        for side in [-1.0, 1.0] {
            let x = 640.0 + side * (r.i.w.x / 2.0 - 4.0);
            mouse(&mut r, x, 25.0, 0.6);
            clear(&r, "at its end");
            mouse(&mut r, x, 300.0, 2.0);
        }
    }

    #[test]
    fn a_tap_opens_it() {
        // A finger moves and presses in the same moment.
        let mut r = Rig::new();
        r.i.cfg.make_way = true;
        r.run(5.0);
        r.i.touch((20.0, 15.0), 640.0);
        r.i.pointer_down((20.0, 15.0), 640.0);
        r.i.pointer_up((20.0, 15.0));
        r.run(0.5);
        assert!(r.i.open && !r.i.loose());
    }

    #[test]
    fn animations_follow_the_screensaver_until_one_is_chosen() {
        let mut r = Rig::new();
        r.i.cfg.motion = Motion::Match;
        r.i.cfg.saver = SaverKind::Winter;
        assert_eq!(r.i.motion(), Motion::Scene(SaverKind::Winter));
        r.i.set_room(1280.0, 1000.0);
        r.i.open_panel(false);
        r.run(0.5);
        r.click(Act::Settings);
        r.click(Act::Motions);
        for m in Motion::all() {
            r.click(Act::Motion(m));
            r.run(7.0);
            assert_eq!(r.i.cfg.motion, m);
        }
        r.click(Act::Motion(Motion::Breathe));
        r.click(Act::Back);
        assert_eq!(r.i.view, View::Settings);
        r.i.cfg.saver = SaverKind::Fall;
        assert_eq!(r.i.motion(), Motion::Breathe);
    }

    #[test]
    fn hiding_leaves_nothing_lit_but_can_be_touched() {
        for dim in [true, false] {
            let mut r = Rig::new();
            r.i.cfg.hide = true;
            r.i.cfg.dim = dim;
            r.i.start();
            r.run(12.0);
            assert_eq!(r.i.a.x, UNSEEN, "the strip or its glow would stay on the screen");
            assert!((r.i.a.x * 255.0) as u8 > 0, "the mouse could not reach it");
            assert_eq!(r.i.y.x, 0.0);
            r.i.pointer_move((60.0, 1.0), 640.0);
            r.run(1.0);
            assert_eq!((r.i.a.x, r.i.mode()), (1.0, Mode::HoverOn));
        }
    }

    #[test]
    fn timer_ends_on_time() {
        let mut r = Rig::new();
        r.i.cfg.duration = 30;
        r.i.start();
        r.fx();
        r.run(1.0);
        assert_eq!(r.i.mini(), "30 min");
        r.i.t += 30.0 * 60.0 - 3.0;
        r.i.tick();
        assert!(r.i.on);
        r.i.t += 3.0;
        r.i.tick();
        assert_eq!(r.fx(), [Fx::Asleep("timer")]);
    }

    #[test]
    fn it_goes_completely_still() {
        let mut r = Rig::new();
        r.run(12.0);
        assert!(!r.i.step(0.016) && !r.i.live());
        assert!(r.i.due() > 5.0, "woke up after only {}s", r.i.due());
    }

    #[test]
    fn every_page_fits_and_every_control_works() {
        for saver in SaverKind::ALL {
            for page in [Act::Settings, Act::Options] {
                let mut r = Rig::new();
                r.i.set_room(1280.0, 1000.0);
                r.i.cfg.saver = saver;
                r.i.cfg.duration = -1;
                r.hover();
                r.click(Act::Open);
                r.click(page);
                let all: Vec<Act> = r.i.widgets.iter().map(|w| w.act).collect();
                assert!(all.len() > 8);
                for w in &r.i.widgets {
                    assert!(w.rect[0] >= 19.0 && w.rect[0] + w.rect[2] <= 365.0, "{w:?} sticks out");
                    assert!(w.rect[1] + w.rect[3] <= r.i.h.to - 8.0, "{w:?} is below the edge {}", r.i.h.to);
                }
                for a in all {
                    if !matches!(a, Act::Back | Act::Fonts(_) | Act::Motions | Act::Choose(Pick::Hours, _) | Act::Flip(Flag::Seconds)) {
                        r.click(a);
                    }
                }
            }
        }
    }

    #[test]
    fn fonts_are_chosen_from_a_list() {
        let mut r = Rig::new();
        r.hover();
        r.click(Act::Open);
        r.click(Act::Settings);
        r.click(Act::Fonts(false));
        r.click(Act::Font(3));
        assert_eq!(r.i.cfg.font, "Font 02");
        r.click(Act::Back);
        assert_eq!(r.i.view, View::Settings);
        r.click(Act::Back);
        r.click(Act::Options);
        r.fx();
        r.click(Act::Fonts(true));
        r.i.wheel(-7.0);
        r.run(0.1);
        assert!(r.i.scroll > 500.0);
        r.click(Act::Font(31));
        assert_eq!((r.i.cfg.words().font.as_str(), r.i.cfg.font.as_str()), ("Georgia", "Font 02"));
        assert_eq!(r.fx(), [Fx::Save]);
        r.click(Act::Back);
        assert_eq!(r.i.view, View::Options);
        // Opening the list again shows the chosen font.
        r.click(Act::Fonts(true));
        let y = r.find(Act::Font(31)).1;
        assert!(y > 0.0 && y < r.i.h.to, "the chosen font is out of view at {y}");
        r.i.act(Act::Font(0));
        assert_eq!(r.i.cfg.words().font, "");
    }

    #[test]
    fn island_colour_follows_dots_and_slider() {
        let mut r = Rig::new();
        r.hover();
        r.click(Act::Open);
        r.click(Act::Settings);
        assert_eq!(r.i.glow.to, 0.5, "the glow should show the colour being chosen");
        r.click(Act::Choose(Pick::Color, 5));
        assert_eq!(r.i.cfg.color, COLORS[5]);
        r.click(Act::Slide(Slide::Hue));
        // The middle of the hue slider is cyan.
        let c = r.i.accent();
        assert!(c.0 < c.1 && (c.1 - c.2).abs() < 0.03, "{c:?}");
        for i in 0..=20 {
            let v = 0.05 + 0.95 * i as f32 / 20.0;
            let c = hue_color(v);
            assert_eq!(readable(c), c);
            let off = (hue_of(c) - v).abs();
            assert!(off < 0.03 || off > 0.92, "{v} came back as {}", hue_of(c));
        }
    }

    #[test]
    fn it_takes_the_colour_of_what_is_behind_it() {
        let sea = || std::iter::repeat_n(0x1e3a8a, 400);
        let mut r = Rig::new();
        r.i.start();
        r.run(8.0);
        assert!(!r.i.can_look(), "it only looks when asked to");
        r.i.act(Act::Flip(Flag::Behind));
        r.run(1.0);
        assert!(r.i.can_look() && r.i.accent() == Color::hex(AMBER));
        assert!(r.i.behind(sea()).is_some());
        r.run(0.1);
        let c = r.i.accent();
        assert!(c != Color::hex(AMBER) && c.0 > 0.7, "it fades, and does not jump: {c:?}");
        r.run(4.0);
        let c = r.i.accent();
        assert!(c.2 > c.0 + 0.2, "{c:?} is not blue");
        // The same again is no reason to move.
        assert!(r.i.behind(sea()).is_none());
        assert!(!r.i.step(0.016) && !r.i.live());
        // Not while it is used, moves, or is hidden.
        r.hover();
        assert!(!r.i.can_look());
        r.i.pointer_leave();
        r.run(8.0);
        assert!(r.i.can_look());
        r.i.set_away(true);
        assert!(!r.i.can_look());
        r.i.set_away(false);
        r.run(2.0);
        // Choosing a colour ends it.
        r.i.set_room(1280.0, 1000.0);
        r.i.open_panel(false);
        r.run(0.5);
        r.click(Act::Settings);
        assert!(r.i.can_look(), "the settings should show the effect");
        r.click(Act::Choose(Pick::Color, 5));
        assert!(!r.i.cfg.match_behind && r.i.accent() == Color::hex(COLORS[5]));
    }

    #[test]
    fn battery_option_needs_a_battery() {
        for has in [true, false] {
            let mut r = Rig::new();
            r.i.now.battery = r.i.now.battery.filter(|_| has);
            r.i.set_room(1280.0, 1000.0);
            r.i.open_panel(false);
            r.run(0.5);
            r.click(Act::Options);
            assert_eq!(r.i.widgets.iter().any(|w| w.act == Act::Flip(Flag::Battery)), has);
        }
    }

    #[test]
    fn small_screens_scroll() {
        let mut r = Rig::new();
        r.i.set_room(1024.0, 480.0);
        r.i.open_panel(false);
        r.run(0.5);
        r.click(Act::Options);
        assert!(r.i.h.to <= 460.0 && r.i.scroll_max > 100.0);
        r.i.wheel(-20.0);
        r.run(0.2);
        assert_eq!(r.i.scroll, r.i.scroll_max);
        assert!(r.find(Act::Slide(Slide::Density)).1 < 460.0);
    }

    #[test]
    fn keyboard_reaches_everything() {
        let mut r = Rig::new();
        r.i.open_panel(true);
        r.run(0.6);
        r.i.key(Key::Press);
        r.run(0.6);
        assert!(r.i.on, "Enter should press the main button");
        for _ in 0..40 {
            r.i.key(Key::Next);
            r.run(0.05);
        }
        r.i.key(Key::Escape);
        r.run(0.5);
        assert!(!r.i.open);
    }

    #[test]
    fn dragging_moves_without_clicking() {
        let mut r = Rig::new();
        r.hover();
        let p = r.find(Act::Start);
        r.i.pointer_down(p, 640.0);
        for x in [630.0, 500.0, 300.0] {
            r.i.pointer_move(p, x);
            r.run(0.1);
        }
        assert!(r.i.cx.x < 600.0, "it must follow the mouse");
        r.i.pointer_up(p);
        r.run(1.0);
        assert!(!r.i.on);
        assert_eq!(r.fx(), [Fx::Save]);
    }

    /// Drags it from the centre to a place across the screen, and lets go.
    fn drag(r: &mut Rig, to: f32) {
        mouse(r, 640.0, 25.0, 0.5);
        if !r.i.hover {
            mouse(r, 640.0, 1.0, 0.8);
            mouse(r, 640.0, 25.0, 0.5);
        }
        assert!(r.i.hover);
        let f = r.i.frame();
        let grip = (640.0 - f[0], 25.0 - f[1]);
        r.i.pointer_down(grip, 640.0);
        for n in 1..=10 {
            r.i.pointer_move(grip, 640.0 + (to - 640.0) * n as f32 / 10.0);
            r.run(0.03);
        }
        r.i.pointer_up(grip);
        r.over = true;
    }

    #[test]
    fn dragged_aside_it_waits_and_walks_back() {
        for (to, way, on) in [(300.0, false, false), (1000.0, true, true), (30.0, true, false), (480.0, false, true)] {
            let mut r = Rig::new();
            r.i.cfg.make_way = way;
            if on {
                r.i.start();
            }
            r.run(6.0);
            drag(&mut r, to);
            // The mouse goes for a tab where the island was, and closes some more.
            mouse(&mut r, 640.0, 20.0, 1.0);
            let there = r.i.cx.x;
            assert!((there - to).abs() < 60.0 && !r.i.hover, "dropped at {to}, it is at {there}");
            for x in [640.0, 700.0, 500.0, 640.0] {
                mouse(&mut r, x, 60.0, 15.0);
                assert!((r.i.cx.x - there).abs() < 0.5 && !r.i.loose(), "it did not wait");
            }
            // Touching it there opens it there.
            mouse(&mut r, there, 25.0, 0.5);
            assert!(r.i.hover && !r.i.loose() && (r.i.cx.x - there).abs() < 90.0);
            mouse(&mut r, 640.0, 80.0, 1.0);
            // The mouse leaves the top of the screen.
            mouse(&mut r, 640.0, 400.0, 0.8);
            assert!(r.i.loose() && !r.i.parked);
            let mut last = f32::MAX;
            while r.i.loose() {
                let s = r.i.melt().unwrap().0;
                let off = (s.eye.0 - 640.0).abs();
                assert!(off < last + 12.0, "it lost its way");
                last = off;
                mouse(&mut r, 640.0, 400.0, 0.05);
            }
            r.run(8.0);
            assert!((r.i.cx.x, r.i.play.is_none(), r.i.watching()) == (640.0, true, false) && last < 1.0);
            assert_eq!((r.i.a.x, r.i.on), (0.45, on));
            assert!(!r.i.step(0.016) && !r.i.live(), "it must come to rest");
        }
    }

    #[test]
    fn it_walks_as_fast_as_it_is_told() {
        let long = |speed: Option<f32>| {
            let mut r = Rig::new();
            r.i.set_room(1280.0, 1000.0);
            if let Some(s) = speed {
                r.i.cfg.walk_speed = s;
            } else {
                // The middle of the slider.
                r.i.cfg.walk_speed = 0.05;
                r.i.open_panel(false);
                r.run(0.5);
                r.click(Act::Settings);
                r.click(Act::Slide(Slide::Walk));
                assert!((r.i.cfg.walk_speed - 0.525).abs() < 0.03, "{}", r.i.cfg.walk_speed);
                return 0.0;
            }
            r.run(6.0);
            drag(&mut r, 300.0);
            while r.i.walking().is_none() {
                assert!(r.i.t < 60.0, "it does not set off");
                mouse(&mut r, 640.0, 400.0, 0.1);
            }
            let long = r.i.walking().unwrap().0.long();
            mouse(&mut r, 640.0, 400.0, long + 1.0);
            assert!(!r.i.loose() && r.i.walk.is_none() && r.i.cx.x == 640.0);
            long
        };
        long(None);
        let (slow, usual, fast) = (long(Some(0.05)), long(Some(0.5)), long(Some(1.0)));
        assert!(slow > usual * 1.8 && usual > fast * 1.8, "{slow:.1}s, {usual:.1}s, {fast:.1}s");
    }

    #[test]
    fn nothing_leaves_it_lying_around() {
        // Hidden when still, with reduced motion, or covered by a full-screen app.
        for case in 0..3 {
            let mut r = Rig::new();
            r.i.cfg.hide = case == 0;
            r.i.calm = case == 1;
            r.run(1.0);
            drag(&mut r, 300.0);
            mouse(&mut r, 640.0, 60.0, 6.0);
            assert!(r.i.parked && r.i.cx.x < 360.0 && !r.i.tuck);
            if case == 2 {
                r.i.set_away(true);
                r.run(2.0);
                r.i.set_away(false);
            }
            mouse(&mut r, 640.0, 400.0, 14.0);
            assert!(!r.i.parked && !r.i.loose() && r.i.cx.x == 640.0 && r.i.tuck == (case == 0), "case {case}");
        }
    }

    #[test]
    fn spans_read_naturally() {
        assert_eq!((span(5), span(60), span(135)), ("5 min".into(), "1 h".into(), "2 h 15 min".into()));
        assert_eq!(hms(3725.2), "1:02:05");
    }
}
