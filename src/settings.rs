//! The choices from the tray menu, kept as plain `name=value` lines.
use crate::platform;
use std::{fs, path::PathBuf};

/// Away from the side where the system puts its icons.
const DEFAULT_PLACE: &str = if cfg!(target_os = "macos") { "left" } else { "right" };

pub struct Settings {
    pub sound: bool,
    pub play: bool,
    pub place: String,
}

fn file() -> Option<PathBuf> {
    platform::settings_dir().map(|d| d.join("settings.txt"))
}

impl Settings {
    pub fn load() -> Settings {
        Settings::read(&file().and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default())
    }

    fn read(text: &str) -> Settings {
        let mut s = Settings { sound: false, play: true, place: DEFAULT_PLACE.into() };
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match (name.trim(), value.trim()) {
                ("sound", v) => s.sound = v == "on",
                ("play", v) => s.play = v == "on",
                ("place", v @ ("left" | "center" | "right")) => s.place = v.into(),
                _ => {}
            }
        }
        s
    }

    pub fn store(&self) {
        let Some(f) = file() else { return };
        if let Some(d) = f.parent() {
            fs::create_dir_all(d).ok();
        }
        let on = |b| if b { "on" } else { "off" };
        fs::write(f, format!("sound={}\nplay={}\nplace={}\n", on(self.sound), on(self.play), self.place)).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn unknown_values_fall_back() {
        let s = Settings::read("sound=on\nplace=');alert(1)//\nplay=off\nx");
        assert!(s.sound && !s.play && s.place == super::DEFAULT_PLACE);
        assert_eq!(Settings::read("place=center").place, "center");
    }
}
