use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub download_dir: Option<String>,
    pub max_active: usize,
    pub connections: usize,
    pub speed_limit: u64,
    pub notify_done: bool,
    pub notify_failed: bool,
    pub theme: String,
    pub accept_browser: bool,
    pub close_to_tray: bool,
    pub sort_by_type: bool,
    pub language: String,
    pub launch_at_startup: bool,
    pub show_finished: bool,
    pub schedule_on: bool,
    pub schedule_from: String,
    pub schedule_to: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En = 0,
    Tr = 1,
    Ru = 2,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        let code = code.to_lowercase();
        if code.starts_with("tr") {
            Self::Tr
        } else if code.starts_with("ru") {
            Self::Ru
        } else {
            Self::En
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Tr,
            2 => Self::Ru,
            _ => Self::En,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: None,
            max_active: 3,
            connections: 8,
            speed_limit: 0,
            notify_done: true,
            notify_failed: true,
            theme: "system".into(),
            accept_browser: true,
            close_to_tray: true,
            sort_by_type: false,
            language: "system".into(),
            launch_at_startup: false,
            show_finished: true,
            schedule_on: false,
            schedule_from: "02:00".into(),
            schedule_to: "08:00".into(),
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        self.max_active = self.max_active.clamp(1, 8);
        self.connections = self.connections.clamp(1, 32);
        if !matches!(self.language.as_str(), "system" | "tr" | "en" | "ru") {
            self.language = "system".into();
        }
        if !matches!(self.theme.as_str(), "system" | "dark" | "light") {
            self.theme = "system".into();
        }
        if minutes(&self.schedule_from).is_none() {
            self.schedule_from = "02:00".into();
        }
        if minutes(&self.schedule_to).is_none() {
            self.schedule_to = "08:00".into();
        }
        self.download_dir = self.download_dir.filter(|d| !d.trim().is_empty());
        self
    }
}

impl Settings {
    pub fn may_start(&self, now: u32) -> bool {
        if !self.schedule_on {
            return true;
        }
        let (Some(from), Some(to)) = (minutes(&self.schedule_from), minutes(&self.schedule_to))
        else {
            return true;
        };
        // gece yarisini gecen aralik: 23:00-07:00 gibi
        if from <= to {
            (from..to).contains(&now)
        } else {
            now >= from || now < to
        }
    }
}

fn minutes(hhmm: &str) -> Option<u32> {
    let (h, m) = hhmm.split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub fn now_minutes() -> u32 {
    use chrono::Timelike;
    let t = chrono::Local::now();
    t.hour() * 60 + t.minute()
}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            path: dir.join("settings.json"),
        }
    }

    pub fn load(&self) -> Settings {
        std::fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
            .unwrap_or_default()
            .sanitized()
    }

    pub fn save(&self, s: &Settings) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(s)?)?;
        std::fs::rename(tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_keeps_defaults() {
        let s: Settings = serde_json::from_str(r#"{"maxActive":5}"#).unwrap();
        assert_eq!(s.max_active, 5);
        assert_eq!(s.connections, 8);
        assert!(s.notify_done);
    }

    #[test]
    fn schedule_window() {
        let mut s = Settings {
            schedule_on: true,
            ..Settings::default()
        };
        assert!(s.may_start(3 * 60));
        assert!(!s.may_start(12 * 60));
        s.schedule_from = "23:00".into();
        s.schedule_to = "07:00".into();
        assert!(s.may_start(23 * 60 + 30) && s.may_start(60));
        assert!(!s.may_start(8 * 60));
        s.schedule_on = false;
        assert!(s.may_start(12 * 60));
    }

    #[test]
    fn sanitize_clamps() {
        let s = Settings {
            max_active: 99,
            connections: 0,
            theme: "neon".into(),
            download_dir: Some("  ".into()),
            schedule_from: "25:99".into(),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!((s.max_active, s.connections), (8, 1));
        assert_eq!(s.theme, "system");
        assert_eq!(s.download_dir, None);
        assert_eq!(s.schedule_from, "02:00");
    }
}
