//! Finds a colour for the island that suits what is behind it.
//!
//! The island is black, so its eye and text have to stay light whatever is there: only the hue
//! comes from the screen, and the brightness and strength are kept within what looks good on black.
//! All of this happens in Oklab, where equal steps look equal, so no hue comes out glaring or dull.

use crate::canvas::Color;

/// Lightness, and the two directions of colour: green to red, and blue to yellow.
pub type Lab = [f32; 3];

fn linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn encoded(v: f32) -> f32 {
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub fn lab(c: Color) -> Lab {
    let (r, g, b) = (linear(c.0), linear(c.1), linear(c.2));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

fn raw([l, a, b]: Lab) -> [f32; 3] {
    let x = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let y = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z, -1.268_438 * x + 2.609_757_4 * y - 0.341_319_38 * z, -0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z]
}

/// Back to a colour of the screen. What it cannot show loses strength, not its hue.
pub fn color(c: Lab) -> Color {
    let mut k = 1.0f32;
    while k > 0.0 && raw([c[0], c[1] * k, c[2] * k]).iter().any(|v| !(-0.002..=1.002).contains(v)) {
        k -= 0.04;
    }
    let k = k.max(0.0);
    let [r, g, b] = raw([c[0], c[1] * k, c[2] * k]).map(|v| encoded(v.clamp(0.0, 1.0)));
    Color(r, g, b)
}

pub fn apart(a: Lab, b: Lab) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

const HUES: usize = 24;

/// The colour that suits a piece of the screen, given as 0xRRGGBB. None without any pixels.
pub fn suits(pixels: impl Iterator<Item = u32>) -> Option<Lab> {
    let (mut n, mut mean, mut hues) = (0f32, [0f32; 3], [[0f32; 3]; HUES]);
    for p in pixels {
        let c = lab(Color::hex(p & 0xff_ffff));
        n += 1.0;
        (0..3).for_each(|i| mean[i] += c[i]);
        let much = c[1].hypot(c[2]);
        if much > 0.035 {
            let at = (c[2].atan2(c[1]) / std::f32::consts::TAU).rem_euclid(1.0) * HUES as f32;
            let h = &mut hues[at as usize % HUES];
            *h = [h[0] + 1.0, h[1] + c[1], h[2] + c[2]];
        }
    }
    if n == 0.0 {
        return None;
    }
    let mean = mean.map(|v| v / n);
    // The most common hue, together with those right beside it. A plain average of a colourful
    // place would be mud.
    let near = |i: usize| [HUES - 1, 0, 1].iter().fold([0f32; 3], |s, d| std::array::from_fn(|j| s[j] + hues[(i + d) % HUES][j]));
    let best = (0..HUES).map(near).max_by(|a, b| a[0].total_cmp(&b[0]))?;
    // A few coloured icons on a white page do not make it colourful.
    let share = ((best[0] / n - 0.08) / 0.24).clamp(0.0, 1.0);
    let share = share * share * (3.0 - 2.0 * share);
    let main = if best[0] > 0.0 { [best[1] / best[0], best[2] / best[0]] } else { [0.0; 2] };
    let (a, b) = (mean[1] + (main[0] - mean[1]) * share, mean[2] + (main[1] - mean[2]) * share);
    let much = a.hypot(b);
    // Dark colours look stronger than they are, so they gain most when they become light.
    let strong = (much * (1.0 + 1.3 * (0.8 - mean[0]).max(0.0))).min(0.135);
    let k = if much > 1e-4 { strong / much } else { 0.0 };
    // White stays bright, and black becomes a soft grey.
    let light = 0.79 + 0.13 * mean[0] - 0.25 * strong;
    Some([light.clamp(0.76, 0.93), a * k, b * k])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hue(c: Lab) -> f32 {
        c[2].atan2(c[1]).to_degrees()
    }
    fn all(v: u32) -> Lab {
        suits(std::iter::repeat_n(v, 500)).unwrap()
    }

    #[test]
    fn colours_survive_the_way_there_and_back() {
        for v in [0x000000, 0xffffff, 0xffb454, 0x123456, 0x00ff00, 0x7cc8ff] {
            let (a, b) = (Color::hex(v), color(lab(Color::hex(v))));
            assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01 && (a.2 - b.2).abs() < 0.01, "{v:06x} became {b:?}");
        }
    }

    #[test]
    fn it_is_always_readable_on_black() {
        for r in 0..6u32 {
            for g in 0..6u32 {
                for b in 0..6u32 {
                    let c = color(all((r * 51) << 16 | (g * 51) << 8 | (b * 51)));
                    let bright = 0.2126 * linear(c.0) + 0.7152 * linear(c.1) + 0.0722 * linear(c.2);
                    assert!((bright + 0.05) / 0.05 > 7.0, "{r}{g}{b} gives {c:?}");
                }
            }
        }
    }

    #[test]
    fn it_keeps_the_hue_and_stays_neutral_on_neutral_places() {
        for v in [0x1e3a8a, 0x0f5132, 0xb91c1c, 0xf59e0b, 0x7c3aed, 0x0891b2] {
            let (from, to) = (lab(Color::hex(v)), all(v));
            let off = (hue(from) - hue(to) + 540.0).rem_euclid(360.0) - 180.0;
            assert!(off.abs() < 2.0 && to[1].hypot(to[2]) > 0.08, "{v:06x} became {to:?}");
        }
        for v in [0xffffff, 0x000000, 0x202124, 0xdee1e6, 0x808080] {
            let c = all(v);
            assert!(c[1].hypot(c[2]) < 0.03, "{v:06x} became {c:?}");
        }
        assert!(all(0xffffff)[0] > all(0x000000)[0] + 0.08);
        assert!(suits(std::iter::empty()).is_none());
    }

    #[test]
    fn small_things_do_not_decide() {
        // A white page with one red icon in twenty, and one that is half red.
        let page = |red: usize| suits((0..1000).map(|i| if i % 100 < red { 0xdd2222 } else { 0xffffff })).unwrap();
        assert!(page(5)[1] < 0.03);
        assert!(page(50)[1] > 0.08);
        // Two colours do not mix into a third.
        let both = suits((0..1000).map(|i| if i % 10 < 6 { 0x1d4ed8 } else { 0xeab308 })).unwrap();
        let off = (hue(both) - hue(lab(Color::hex(0x1d4ed8))) + 540.0).rem_euclid(360.0) - 180.0;
        assert!(off.abs() < 8.0, "{both:?}");
    }

    #[test]
    #[ignore = "draws pictures to look at"]
    fn tint_pictures() {
        use crate::canvas::{Canvas, BLACK};
        let mut p = crate::paint::Paint::new(1920, 960, 3.0);
        let places: [&[u32]; 24] = [
            &[0xffffff],
            &[0xdee1e6, 0xffffff],
            &[0x202124, 0x35363a],
            &[0x000000],
            &[0x1e1e1e, 0x252526, 0x007acc],
            &[0x0f172a],
            &[0x1e3a8a],
            &[0x2563eb],
            &[0x0891b2],
            &[0x0f766e],
            &[0x166534],
            &[0x84cc16],
            &[0xeab308],
            &[0xf97316],
            &[0xb91c1c],
            &[0xbe185d],
            &[0x7c3aed],
            &[0x4c1d95],
            &[0x33507a, 0x4a6288, 0x6d7a94],
            &[0xb98f7c, 0x9a8f96],
            &[0x8fbce6, 0xe8d9c0],
            &[0x2d4a22, 0x5a7a3a, 0x8aa05a],
            &[0xf3e8ff],
            &[0x5b3a29, 0x7a4a30],
        ];
        for (i, place) in places.iter().enumerate() {
            let (x, y) = ((i % 6) as f32 * 106.6, (i / 6) as f32 * 80.0);
            for (n, v) in place.iter().enumerate() {
                p.rect(x + n as f32 * 106.6 / place.len() as f32, y, 106.6 / place.len() as f32, 80.0, Color::hex(*v), 1.0);
            }
            let c = color(suits(place.iter().copied()).unwrap());
            p.round(x + 8.0, y + 12.0, 90.0, 30.0, 15.0, BLACK, 1.0);
            p.eye(x + 28.0, y + 27.0, 0.8, 1.0, (0.0, 0.0), c);
            p.round(x + 45.0, y + 24.0, 40.0, 6.0, 3.0, c, 1.0);
            // Asleep, and dimmed as it is most of the time.
            p.push_look(0.0, 0.0, 1.0, 0.0, 0.45);
            p.round(x + 30.0, y + 48.0, 46.0, 26.0, 13.0, BLACK, 1.0);
            p.eye(x + 53.0, y + 61.0, 0.8, 0.0, (0.0, 0.0), Color::hex(0x98989f).mix(c, 0.5));
            p.pop();
        }
        p.save("tint");
    }
}
