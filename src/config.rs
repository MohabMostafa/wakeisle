//! User settings, stored as a readable "key = value" text file.
//! Anything missing or invalid falls back to its default, so a damaged file can never stop the app.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SaverKind {
    Matrix,
    Drift,
    Aurora,
    Spring,
    Summer,
    Fall,
    Winter,
    LastLight,
    Christmas,
    PixelTown,
    BlockWorld,
}

pub const SAVERS: usize = 11;
/// The first screensaver that is a scene. Scenes share the same three sliders.
pub const SCENE: usize = SaverKind::Spring as usize;

impl SaverKind {
    pub const ALL: [SaverKind; SAVERS] = [
        SaverKind::Matrix,
        SaverKind::Drift,
        SaverKind::Aurora,
        SaverKind::Spring,
        SaverKind::Summer,
        SaverKind::Fall,
        SaverKind::Winter,
        SaverKind::LastLight,
        SaverKind::Christmas,
        SaverKind::PixelTown,
        SaverKind::BlockWorld,
    ];
    pub fn name(self) -> &'static str {
        ["Matrix", "Drift", "Aurora", "Spring", "Summer", "Fall", "Winter", "Last Light", "Christmas", "Pixel Town", "Block World"][self as usize]
    }
    pub fn key(self) -> &'static str {
        ["matrix", "drift", "aurora", "spring", "summer", "fall", "winter", "last_light", "christmas", "pixel_town", "block_world"][self as usize]
    }
    /// Which entry of "scenes" belongs to it.
    pub fn scene(self) -> Option<usize> {
        (self as usize).checked_sub(SCENE)
    }
}

/// What the resting island does from time to time, so that its lights never stay in one place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motion {
    /// The scene of whichever screensaver is chosen.
    Match,
    Off,
    /// Black goo that clings to the top edge and drops back into place.
    Ooze,
    Breathe,
    Look,
    Scene(SaverKind),
}

impl Motion {
    pub fn all() -> impl Iterator<Item = Motion> {
        [Motion::Ooze, Motion::Match, Motion::Off, Motion::Breathe, Motion::Look].into_iter().chain(SaverKind::ALL.into_iter().map(Motion::Scene))
    }
    pub fn name(self) -> &'static str {
        match self {
            Motion::Match => "Match the screensaver",
            Motion::Off => "None",
            Motion::Ooze => "Cling to the top edge",
            Motion::Breathe => "Breathe",
            Motion::Look => "Look around",
            Motion::Scene(k) => k.name(),
        }
    }
    fn key(self) -> &'static str {
        match self {
            // "match" was saved for everyone before 0.3.0, chosen or not, and now means the goo.
            Motion::Match => "screensaver",
            Motion::Off => "none",
            Motion::Ooze => "ooze",
            Motion::Breathe => "breathe",
            Motion::Look => "look",
            Motion::Scene(k) => k.key(),
        }
    }
}

pub const MAX_MESSAGE: usize = 60;

/// The text every screensaver can show.
#[derive(Clone, PartialEq, Debug)]
pub struct TextOpts {
    pub message: String,
    pub clock: bool,
    pub h24: bool,
    pub seconds: bool,
    pub date: bool,
    /// Shown only on a PC that has a battery.
    pub battery: bool,
    /// Name of an installed font. Empty means the usual one.
    pub font: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SceneOpts {
    pub speed: f32,
    pub amount: f32,
    pub bright: f32,
}

/// The colour of the island's text, eye and glow unless the user picks another.
pub const AMBER: u32 = 0xffb454;

/// Lightens a colour until it can be read on the black island.
pub fn readable(v: u32) -> u32 {
    let ch = |s: u32| (v >> s & 255) as f32;
    let lum = (ch(16) * 0.3 + ch(8) * 0.59 + ch(0) * 0.11) / 255.0;
    let t = ((0.42 - lum) / (1.0 - lum).max(0.01)).clamp(0.0, 1.0);
    [16, 8, 0].into_iter().fold(0, |o, s| o | ((ch(s) + (255.0 - ch(s)) * t).round() as u32) << s)
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    /// Minutes to stay awake. 0 = until stopped, -1 = use "custom".
    pub duration: i32,
    pub custom: i32,
    pub saver: SaverKind,
    /// Minutes away before the screensaver starts. 0 = never.
    pub idle: i32,
    pub dim: bool,
    pub hide: bool,
    /// An experiment: melt into the top edge when the mouse comes, so that it reaches what is
    /// behind the island.
    pub make_way: bool,
    pub verbose: bool,
    /// The monitor the island is on.
    pub monitor: String,
    /// Font of the island, and the colour of its text and glow.
    pub font: String,
    pub color: u32,
    /// Take the colour from what is behind the island instead.
    pub match_behind: bool,
    /// How fast it walks back to the centre.
    pub walk_speed: f32,
    pub motion: Motion,
    pub text: [TextOpts; SAVERS],
    pub scenes: [SceneOpts; SAVERS - SCENE],
    pub matrix_color: usize,
    pub glyphs: usize,
    pub matrix_speed: f32,
    pub density: f32,
    pub weight: usize,
    pub drift_color: usize,
    pub drift_bright: f32,
    pub palette: usize,
    pub aurora_speed: f32,
    pub aurora_bright: f32,
}

impl Default for Config {
    fn default() -> Self {
        let text = |message: &str| TextOpts { message: message.into(), clock: true, h24: true, seconds: false, date: true, battery: true, font: String::new() };
        Config {
            duration: 0,
            custom: 45,
            saver: SaverKind::Matrix,
            idle: 5,
            dim: true,
            hide: false,
            make_way: false,
            verbose: false,
            monitor: String::new(),
            font: String::new(),
            color: AMBER,
            match_behind: false,
            walk_speed: 0.5,
            motion: Motion::Ooze,
            text: std::array::from_fn(|i| text(if i == 0 { "Back in five minutes" } else { "" })),
            scenes: [SceneOpts { speed: 0.5, amount: 0.5, bright: 0.75 }; SAVERS - SCENE],
            matrix_color: 0,
            glyphs: 0,
            matrix_speed: 0.5,
            density: 0.55,
            weight: 0,
            drift_color: 0,
            drift_bright: 0.7,
            palette: 0,
            aurora_speed: 0.4,
            aurora_bright: 0.6,
        }
    }
}

pub fn clean_message(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(MAX_MESSAGE).collect()
}

fn clean_font(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(80).collect()
}

impl Config {
    pub fn minutes(&self) -> i32 {
        if self.duration < 0 {
            self.custom
        } else {
            self.duration
        }
    }
    pub fn words(&self) -> &TextOpts {
        &self.text[self.saver as usize]
    }
    pub fn words_mut(&mut self) -> &mut TextOpts {
        &mut self.text[self.saver as usize]
    }

    pub fn to_text(&self) -> String {
        let mut s = String::from("# Wakeisle settings. Delete this file to go back to the defaults.\r\n");
        let mut put = |k: &str, v: String| {
            s.push_str(k);
            s.push_str(" = ");
            s.push_str(&v);
            s.push_str("\r\n");
        };
        put("duration", self.duration.to_string());
        put("custom", self.custom.to_string());
        put("screensaver", self.saver.key().into());
        put("idle", self.idle.to_string());
        put("dim", self.dim.to_string());
        put("hide", self.hide.to_string());
        put("make_way", self.make_way.to_string());
        put("detailed_log", self.verbose.to_string());
        put("monitor", self.monitor.clone());
        put("island.font", self.font.clone());
        put("island.color", format!("{:06x}", self.color));
        put("island.match_behind", self.match_behind.to_string());
        put("island.walk_speed", format!("{:.2}", self.walk_speed));
        put("island.animation", self.motion.key().into());
        for k in SaverKind::ALL {
            let (t, p) = (&self.text[k as usize], k.key());
            put(&format!("{p}.message"), t.message.clone());
            put(&format!("{p}.clock"), t.clock.to_string());
            put(&format!("{p}.24_hour"), t.h24.to_string());
            put(&format!("{p}.seconds"), t.seconds.to_string());
            put(&format!("{p}.date"), t.date.to_string());
            put(&format!("{p}.battery"), t.battery.to_string());
            put(&format!("{p}.font"), t.font.clone());
            if let Some(s) = k.scene().map(|i| &self.scenes[i]) {
                put(&format!("{p}.speed"), format!("{:.2}", s.speed));
                put(&format!("{p}.amount"), format!("{:.2}", s.amount));
                put(&format!("{p}.brightness"), format!("{:.2}", s.bright));
            }
        }
        put("matrix.color", self.matrix_color.to_string());
        put("matrix.glyphs", self.glyphs.to_string());
        put("matrix.speed", format!("{:.2}", self.matrix_speed));
        put("matrix.density", format!("{:.2}", self.density));
        put("drift.weight", self.weight.to_string());
        put("drift.color", self.drift_color.to_string());
        put("drift.brightness", format!("{:.2}", self.drift_bright));
        put("aurora.palette", self.palette.to_string());
        put("aurora.speed", format!("{:.2}", self.aurora_speed));
        put("aurora.brightness", format!("{:.2}", self.aurora_bright));
        s
    }

    /// Reads settings, returning the names of any entries that had to be ignored.
    pub fn from_text(s: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut bad = Vec::new();
        for line in s.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                bad.push("(line without '=')".into());
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            if c.set(k, v).is_none() {
                bad.push(k.chars().take(40).collect());
            }
        }
        (c, bad)
    }

    fn set(&mut self, k: &str, v: &str) -> Option<()> {
        fn whole(v: &str, lo: i32, hi: i32) -> Option<i32> {
            v.parse().ok().filter(|n| (lo..=hi).contains(n))
        }
        fn part(v: &str, lo: f32) -> Option<f32> {
            v.parse::<f32>().ok().filter(|n| n.is_finite()).map(|n| n.clamp(lo, 1.0))
        }
        fn pick(v: &str, n: usize) -> Option<usize> {
            v.parse().ok().filter(|i| *i < n)
        }
        match k {
            "duration" => self.duration = whole(v, -1, 1440)?,
            "custom" => self.custom = whole(v, 15, 720)?,
            "screensaver" => self.saver = SaverKind::ALL.into_iter().find(|s| s.key() == v)?,
            "idle" => self.idle = whole(v, 0, 240)?,
            "dim" => self.dim = v.parse().ok()?,
            "hide" => self.hide = v.parse().ok()?,
            "make_way" => self.make_way = v.parse().ok()?,
            "detailed_log" => self.verbose = v.parse().ok()?,
            "monitor" => self.monitor = v.chars().take(64).collect(),
            // Saved until 0.2.0. The island now stays in the centre.
            "across" => {}
            "island.font" => self.font = clean_font(v),
            "island.color" => self.color = readable(u32::from_str_radix(v, 16).ok().filter(|c| *c <= 0xff_ffff)?),
            "island.match_behind" => self.match_behind = v.parse().ok()?,
            "island.walk_speed" => self.walk_speed = part(v, 0.05)?,
            "island.animation" => {
                self.motion = match v {
                    "match" | "glide" => Motion::Ooze,
                    _ => Motion::all().find(|m| m.key() == v)?,
                }
            }
            "matrix.color" => self.matrix_color = pick(v, 5)?,
            "matrix.glyphs" => self.glyphs = pick(v, 3)?,
            "matrix.speed" => self.matrix_speed = part(v, 0.05)?,
            "matrix.density" => self.density = part(v, 0.05)?,
            "drift.weight" => self.weight = pick(v, 3)?,
            "drift.color" => self.drift_color = pick(v, 5)?,
            "drift.brightness" => self.drift_bright = part(v, 0.05)?,
            "aurora.palette" => self.palette = pick(v, 3)?,
            "aurora.speed" => self.aurora_speed = part(v, 0.05)?,
            "aurora.brightness" => self.aurora_bright = part(v, 0.05)?,
            _ => {
                let (p, f) = k.split_once('.')?;
                let kind = SaverKind::ALL.into_iter().find(|s| s.key() == p)?;
                if let ("speed" | "amount" | "brightness", Some(i)) = (f, kind.scene()) {
                    let (n, s) = (part(v, 0.05)?, &mut self.scenes[i]);
                    *match f {
                        "speed" => &mut s.speed,
                        "amount" => &mut s.amount,
                        _ => &mut s.bright,
                    } = n;
                    return Some(());
                }
                let t = &mut self.text[kind as usize];
                match f {
                    "message" => t.message = clean_message(v),
                    "clock" => t.clock = v.parse().ok()?,
                    "24_hour" => t.h24 = v.parse().ok()?,
                    "seconds" => t.seconds = v.parse().ok()?,
                    "date" => t.date = v.parse().ok()?,
                    "battery" => t.battery = v.parse().ok()?,
                    "font" => t.font = clean_font(v),
                    _ => return None,
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_a_round_trip() {
        let mut c = Config { duration: -1, custom: 90, saver: SaverKind::Aurora, idle: 0, hide: true, make_way: true, match_behind: true, walk_speed: 0.8, ..Default::default() };
        c.text[1].message = "a = b # not a comment, سأعود".into();
        c.text[2].h24 = false;
        c.glyphs = 2;
        c.font = "Comic Sans MS".into();
        c.color = 0x7cc8ff;
        c.motion = Motion::Scene(SaverKind::LastLight);
        c.text[7].font = "Georgia".into();
        c.text[8].battery = false;
        c.scenes[4].speed = 0.9;
        c.scenes[5].amount = 0.25;
        c.scenes[7].bright = 0.35;
        c.text[10].message = "hello".into();
        let (d, bad) = Config::from_text(&c.to_text());
        assert_eq!(c, d);
        assert!(bad.is_empty());
    }
    #[test]
    fn damaged_files_fall_back_to_defaults() {
        let (c, bad) = Config::from_text("idle = -9\nduration = banana\nmatrix.color = 99\nmatrix.speed = NaN\nnonsense\nwhat.ever = 1\ndim = false");
        assert_eq!(c, Config { dim: false, ..Default::default() });
        assert_eq!(bad.len(), 6);
    }
    #[test]
    fn settings_from_the_first_version_still_load() {
        let (c, bad) = Config::from_text("screensaver = aurora\naurora.message = hi\naurora.speed = 0.70\ndrift.date = false");
        assert!(bad.is_empty());
        assert_eq!((c.saver, c.text[2].message.as_str(), c.aurora_speed, c.text[1].date), (SaverKind::Aurora, "hi", 0.7, false));
        assert_eq!(c.color, AMBER);
    }
    #[test]
    fn everyone_gets_the_lap_once_and_can_choose_again() {
        for old in ["match", "glide"] {
            let (mut c, bad) = Config::from_text(&format!("across = 0.2000\nisland.animation = {old}"));
            assert!(bad.is_empty());
            assert_eq!(c.motion, Motion::Ooze);
            c.motion = Motion::Match;
            assert_eq!(Config::from_text(&c.to_text()).0.motion, Motion::Match);
        }
    }
    #[test]
    fn island_colours_can_always_be_read() {
        for v in [0x000000, 0x0000ff, 0x202020, 0x7a0000] {
            let c = readable(v);
            let lum = (c >> 16) as f32 * 0.3 + (c >> 8 & 255) as f32 * 0.59 + (c & 255) as f32 * 0.11;
            assert!(lum > 100.0, "{v:06x} became {c:06x}");
            assert_eq!(readable(c), c);
        }
        assert_eq!(readable(AMBER), AMBER);
        assert_eq!(Config::from_text("island.color = zebra").1.len(), 1);
    }
    #[test]
    fn messages_are_limited_and_single_line() {
        let m = clean_message(&"x\ny".repeat(50));
        assert_eq!(m.chars().count(), MAX_MESSAGE);
        assert!(!m.contains('\n'));
    }
}
