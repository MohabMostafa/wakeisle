//! User settings, stored as a readable "key = value" text file.
//! Anything missing or invalid falls back to its default, so a damaged file can never stop the app.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SaverKind {
    Matrix,
    Drift,
    Aurora,
}

impl SaverKind {
    pub const ALL: [SaverKind; 3] = [SaverKind::Matrix, SaverKind::Drift, SaverKind::Aurora];
    pub fn name(self) -> &'static str {
        ["Matrix", "Drift", "Aurora"][self as usize]
    }
    fn key(self) -> &'static str {
        ["matrix", "drift", "aurora"][self as usize]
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
    pub verbose: bool,
    /// Where the pill sits: which monitor, and how far across it (0 to 1).
    pub monitor: String,
    pub across: f32,
    pub text: [TextOpts; 3],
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
        let text = |message: &str| TextOpts { message: message.into(), clock: true, h24: true, seconds: false, date: true };
        Config {
            duration: 0,
            custom: 45,
            saver: SaverKind::Matrix,
            idle: 5,
            dim: true,
            hide: false,
            verbose: false,
            monitor: String::new(),
            across: 0.5,
            text: [text("Back in five minutes"), text(""), text("")],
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
        put("detailed_log", self.verbose.to_string());
        put("monitor", self.monitor.clone());
        put("across", format!("{:.4}", self.across));
        for k in SaverKind::ALL {
            let (t, p) = (&self.text[k as usize], k.key());
            put(&format!("{p}.message"), t.message.clone());
            put(&format!("{p}.clock"), t.clock.to_string());
            put(&format!("{p}.24_hour"), t.h24.to_string());
            put(&format!("{p}.seconds"), t.seconds.to_string());
            put(&format!("{p}.date"), t.date.to_string());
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
            "detailed_log" => self.verbose = v.parse().ok()?,
            "monitor" => self.monitor = v.chars().take(64).collect(),
            "across" => self.across = part(v, 0.0)?,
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
                let i = SaverKind::ALL.into_iter().find(|s| s.key() == p)? as usize;
                let t = &mut self.text[i];
                match f {
                    "message" => t.message = clean_message(v),
                    "clock" => t.clock = v.parse().ok()?,
                    "24_hour" => t.h24 = v.parse().ok()?,
                    "seconds" => t.seconds = v.parse().ok()?,
                    "date" => t.date = v.parse().ok()?,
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
        let mut c = Config { duration: -1, custom: 90, saver: SaverKind::Aurora, idle: 0, hide: true, across: 0.25, ..Default::default() };
        c.text[1].message = "a = b # not a comment, سأعود".into();
        c.text[2].h24 = false;
        c.glyphs = 2;
        let (d, bad) = Config::from_text(&c.to_text());
        assert_eq!(c, d);
        assert!(bad.is_empty());
    }
    #[test]
    fn damaged_files_fall_back_to_defaults() {
        let (c, bad) = Config::from_text("idle = -9\nduration = banana\nmatrix.color = 99\nacross = NaN\nnonsense\nwhat.ever = 1\ndim = false");
        assert_eq!(c, Config { dim: false, ..Default::default() });
        assert_eq!(bad.len(), 6);
    }
    #[test]
    fn messages_are_limited_and_single_line() {
        let m = clean_message(&"x\ny".repeat(50));
        assert_eq!(m.chars().count(), MAX_MESSAGE);
        assert!(!m.contains('\n'));
    }
}
