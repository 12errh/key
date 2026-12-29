//! User configuration and XDG path resolution.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::content::{Mode, QuoteLength, TIME_OPTIONS, TestSettings, WORD_OPTIONS};
use crate::themes::Theme;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub theme: String,
    pub mode: Mode,
    pub time_secs: u64,
    pub word_count: usize,
    pub quote_length: QuoteLength,
    pub punctuation: bool,
    pub numbers: bool,
    pub live_stats: bool,
    /// Subtle motion: brand blink and liquid typing caret.
    pub animations: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "mocha".to_owned(),
            mode: Mode::Time,
            time_secs: 30,
            word_count: 25,
            quote_length: QuoteLength::Medium,
            punctuation: false,
            numbers: false,
            live_stats: true,
            animations: true,
        }
    }
}

impl Config {
    pub fn theme(&self) -> &'static Theme {
        Theme::by_id(&self.theme).unwrap_or(&crate::themes::THEMES[0])
    }

    pub fn settings(&self) -> TestSettings {
        TestSettings {
            mode: self.mode,
            time_secs: self.time_secs,
            word_count: self.word_count,
            quote_length: self.quote_length,
            punctuation: self.punctuation,
            numbers: self.numbers,
        }
    }

    /// Clamp values loaded from disk or built by future versions.
    pub fn sanitize(&mut self) {
        if Theme::by_id(&self.theme).is_none() {
            self.theme = "mocha".to_owned();
        } else if let Some(theme) = Theme::by_id(&self.theme) {
            self.theme = theme.id.to_owned();
        }
        if !TIME_OPTIONS.contains(&self.time_secs) {
            self.time_secs = 30;
        }
        if !WORD_OPTIONS.contains(&self.word_count) {
            self.word_count = 25;
        }
    }

    pub fn cycle_theme(&mut self) {
        let current = Theme::by_id(&self.theme)
            .and_then(|theme| crate::themes::THEMES.iter().position(|t| t.id == theme.id))
            .unwrap_or(0);
        self.theme = crate::themes::THEMES[Theme::next_index(current)]
            .id
            .to_owned();
    }

    /// Load configuration. A missing file yields defaults; unknown keys and
    /// malformed values are ignored.
    pub fn load(path: &Path) -> Config {
        Self::load_checked(path).0
    }

    /// Load configuration and report read failures other than a missing file.
    pub fn load_checked(path: &Path) -> (Config, Option<String>) {
        match fs::read_to_string(path) {
            Ok(text) => (Config::parse(&text), None),
            Err(err) if err.kind() == io::ErrorKind::NotFound => (Config::default(), None),
            Err(err) => (
                Config::default(),
                Some(format!("could not read config {}: {err}", path.display())),
            ),
        }
    }

    pub fn parse(text: &str) -> Config {
        let mut config = Config::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();
            match key.as_str() {
                "theme" => config.theme = value.to_ascii_lowercase(),
                "mode" => {
                    if let Some(mode) = Mode::from_id(value) {
                        config.mode = mode;
                    }
                }
                "time" | "time_secs" => {
                    if let Ok(secs) = value.parse::<u64>() {
                        config.time_secs = secs;
                    }
                }
                "words" | "word_count" => {
                    if let Ok(count) = value.parse::<usize>() {
                        config.word_count = count;
                    }
                }
                "quote" | "quote_length" => {
                    if let Some(length) = QuoteLength::from_id(value) {
                        config.quote_length = length;
                    }
                }
                "punctuation" => {
                    if let Some(flag) = parse_bool(value) {
                        config.punctuation = flag;
                    }
                }
                "numbers" => {
                    if let Some(flag) = parse_bool(value) {
                        config.numbers = flag;
                    }
                }
                "live_stats" => {
                    if let Some(flag) = parse_bool(value) {
                        config.live_stats = flag;
                    }
                }
                "animations" => {
                    if let Some(flag) = parse_bool(value) {
                        config.animations = flag;
                    }
                }
                _ => {}
            }
        }
        config.sanitize();
        config
    }

    pub fn to_text(&self) -> String {
        format!(
            "# key configuration\n\
             theme = {}\n\
             mode = {}\n\
             time = {}\n\
             words = {}\n\
             quote = {}\n\
             punctuation = {}\n\
             numbers = {}\n\
             live_stats = {}\n\
             animations = {}\n",
            self.theme,
            self.mode.id(),
            self.time_secs,
            self.word_count,
            self.quote_length.id(),
            self.punctuation,
            self.numbers,
            self.live_stats,
            self.animations
        )
    }

    /// Write the config atomically (temp file + rename in the same directory).
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "config".to_owned());
        let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
        if let Err(err) = fs::write(&tmp, self.to_text()) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err);
        }
        Ok(())
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// File locations for config and history, following the XDG base directory
/// specification with sensible dot-directory fallbacks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    pub config: PathBuf,
    pub history: PathBuf,
}

impl Paths {
    pub fn from_env() -> Self {
        let config_home = env_path("XDG_CONFIG_HOME")
            .or_else(|| env_path("APPDATA"))
            .or_else(|| home_dir().map(|home| home.join(".config")))
            .unwrap_or_else(|| PathBuf::from(".config"));
        let data_home = env_path("XDG_DATA_HOME")
            .or_else(|| env_path("LOCALAPPDATA"))
            .or_else(|| home_dir().map(|home| home.join(".local").join("share")))
            .unwrap_or_else(|| PathBuf::from(".local").join("share"));
        Self {
            config: config_home.join("key").join("config"),
            history: data_home.join("key").join("history.tsv"),
        }
    }

    pub fn in_dir(dir: &Path) -> Self {
        Self {
            config: dir.join("config"),
            history: dir.join("history.tsv"),
        }
    }
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn home_dir() -> Option<PathBuf> {
    env_path("HOME").or_else(|| env_path("USERPROFILE"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "key-config-test-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_are_valid() {
        let mut config = Config::default();
        config.sanitize();
        assert_eq!(config, Config::default());
        assert_eq!(config.theme().id, "mocha");
        assert_eq!(config.mode, Mode::Time);
        assert!(config.live_stats);
        assert!(!config.punctuation && !config.numbers);
    }

    #[test]
    fn parse_reads_all_fields_and_ignores_noise() {
        let text = "\
            # comment\n\
            theme = Nord # inline comment\n\
            mode = words\n\
            time = 60\n\
            words = 50\n\
            quote = long\n\
            punctuation = yes\n\
            numbers = 1\n\
            live_stats = off\n\
            animations = false\n\
            unknown = whatever\n\
            malformed line\n\
            words = nope\n";
        let config = Config::parse(text);
        assert_eq!(config.theme, "nord");
        assert_eq!(config.mode, Mode::Words);
        assert_eq!(config.time_secs, 60);
        assert_eq!(config.word_count, 50);
        assert_eq!(config.quote_length, QuoteLength::Long);
        assert!(config.punctuation);
        assert!(config.numbers);
        assert!(!config.live_stats);
        assert!(!config.animations);
    }

    #[test]
    fn invalid_values_fall_back_to_defaults() {
        let config = Config::parse(
            "theme = neon\nmode = zen\ntime = 17\nwords = 3\nquote = epic\npunctuation = maybe\n",
        );
        let default = Config::default();
        assert_eq!(config.theme, default.theme);
        assert_eq!(config.mode, default.mode);
        assert_eq!(config.time_secs, default.time_secs);
        assert_eq!(config.word_count, default.word_count);
        assert_eq!(config.quote_length, default.quote_length);
        assert_eq!(config.punctuation, default.punctuation);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("nested").join("config");
        let config = Config {
            theme: "tokyo".into(),
            mode: Mode::Quote,
            quote_length: QuoteLength::Long,
            punctuation: true,
            live_stats: false,
            ..Config::default()
        };
        config.save(&path).unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded, config);
        // No temp files are left behind.
        let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_file_loads_defaults() {
        let dir = temp_dir("missing");
        let loaded = Config::load(&dir.join("does-not-exist"));
        assert_eq!(loaded, Config::default());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cycling_the_theme_visits_every_theme_and_wraps() {
        let mut config = Config::default();
        let first = config.theme.clone();
        let mut seen = vec![config.theme.clone()];
        for _ in 0..crate::themes::THEMES.len() {
            config.cycle_theme();
            seen.push(config.theme.clone());
        }
        assert_eq!(config.theme, first);
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), crate::themes::THEMES.len());
    }

    #[test]
    fn xdg_layout_is_used_when_present() {
        let paths = Paths::from_env();
        assert!(paths.config.ends_with("key/config"));
        assert!(paths.history.ends_with("key/history.tsv"));
        let custom = Paths::in_dir(Path::new("/tmp/example"));
        assert_eq!(custom.config, PathBuf::from("/tmp/example/config"));
    }
}
