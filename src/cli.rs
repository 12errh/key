//! Command-line parsing, help text and small informational outputs.
//!
//! Hand-rolled on purpose: the whole parser is a few dozen lines with no
//! dependencies, and every message is written for a human.

use std::fmt;
use std::path::PathBuf;

use ratatui::style::Color;

use crate::config::Config;
use crate::content::{Mode, QuoteLength, TIME_OPTIONS, WORD_OPTIONS, custom_words};
use crate::themes::THEMES;

/// Parsed command-line flags. `None` means "leave the configured value alone".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cli {
    pub help: bool,
    pub version: bool,
    pub themes: bool,
    pub no_save: bool,
    pub theme: Option<String>,
    pub mode: Option<Mode>,
    pub time: Option<u64>,
    pub words: Option<usize>,
    pub quote: Option<QuoteLength>,
    pub punctuation: Option<bool>,
    pub numbers: Option<bool>,
    pub live_stats: Option<bool>,
    pub animations: Option<bool>,
    /// Inline custom text (normalized to single-space-separated words).
    pub text: Option<String>,
    /// File containing custom text; `-` reads standard input.
    pub file: Option<PathBuf>,
}

impl Cli {
    /// Apply the flags to an in-memory configuration. Nothing is written to
    /// disk here: command-line choices are a session-only overlay. In-app
    /// changes persist only the fields changed in-app.
    pub fn apply(&self, config: &mut Config) {
        if let Some(theme) = &self.theme {
            config.theme = theme.clone();
        }
        if let Some(mode) = self.mode {
            config.mode = mode;
        }
        if let Some(time) = self.time {
            config.time_secs = time;
        }
        if let Some(words) = self.words {
            config.word_count = words;
        }
        if let Some(quote) = self.quote {
            config.quote_length = quote;
        }
        if let Some(value) = self.punctuation {
            config.punctuation = value;
        }
        if let Some(value) = self.numbers {
            config.numbers = value;
        }
        if let Some(value) = self.live_stats {
            config.live_stats = value;
        }
        if let Some(value) = self.animations {
            config.animations = value;
        }
        config.sanitize();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CliError {
    message: String,
}

impl CliError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}

/// Parse arguments (without the program name).
pub fn parse(args: &[String]) -> Result<Cli, CliError> {
    let mut cli = Cli::default();
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        index += 1;

        // Long options accept both `--flag value` and `--flag=value`.
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (arg, None),
        };

        match name {
            "-h" | "--help" => {
                reject_value(arg, name, inline)?;
                cli.help = true;
            }
            "-V" | "--version" => {
                reject_value(arg, name, inline)?;
                cli.version = true;
            }
            "--themes" => {
                reject_value(arg, name, inline)?;
                cli.themes = true;
            }
            "--no-save" => {
                reject_value(arg, name, inline)?;
                cli.no_save = true;
            }
            "--punctuation" => {
                reject_value(arg, name, inline)?;
                cli.punctuation = Some(true);
            }
            "--numbers" => {
                reject_value(arg, name, inline)?;
                cli.numbers = Some(true);
            }
            "--live-stats" => {
                reject_value(arg, name, inline)?;
                cli.live_stats = Some(true);
            }
            "--no-live-stats" => {
                reject_value(arg, name, inline)?;
                cli.live_stats = Some(false);
            }
            "--animations" => {
                reject_value(arg, name, inline)?;
                cli.animations = Some(true);
            }
            "--no-animations" => {
                reject_value(arg, name, inline)?;
                cli.animations = Some(false);
            }
            "--text" => {
                let value = take_value(name, inline, args, &mut index)?;
                let words = custom_words(value).map_err(CliError::new)?;
                cli.text = Some(words.join(" "));
            }
            "--file" => {
                let value = take_value(name, inline, args, &mut index)?;
                cli.file = Some(PathBuf::from(value));
            }
            "--theme" => {
                let value = take_value(name, inline, args, &mut index)?;
                let Some(theme) = crate::themes::Theme::by_id(value) else {
                    let known: Vec<&str> = THEMES.iter().map(|theme| theme.id).collect();
                    return Err(CliError::new(format!(
                        "unknown theme '{value}' (available: {})",
                        known.join(", ")
                    )));
                };
                cli.theme = Some(theme.id.to_owned());
            }
            "--mode" => {
                let value = take_value(name, inline, args, &mut index)?;
                let Some(mode) = Mode::from_id(value) else {
                    return Err(CliError::new(format!(
                        "invalid mode '{value}' (expected time, words or quote)"
                    )));
                };
                cli.mode = Some(mode);
            }
            "--time" => {
                let value = take_value(name, inline, args, &mut index)?;
                let secs = value.parse::<u64>().unwrap_or(0);
                if !TIME_OPTIONS.contains(&secs) {
                    return Err(CliError::new(format!(
                        "invalid time '{value}' (expected one of {})",
                        list(TIME_OPTIONS.iter())
                    )));
                }
                cli.time = Some(secs);
                // Choosing a length implies the matching mode, so
                // `key --time 60` does what it looks like it should.
                cli.mode = Some(Mode::Time);
            }
            "--words" => {
                let value = take_value(name, inline, args, &mut index)?;
                let count = value.parse::<usize>().unwrap_or(0);
                if !WORD_OPTIONS.contains(&count) {
                    return Err(CliError::new(format!(
                        "invalid word count '{value}' (expected one of {})",
                        list(WORD_OPTIONS.iter())
                    )));
                }
                cli.words = Some(count);
                cli.mode = Some(Mode::Words);
            }
            "--quote" => {
                let value = take_value(name, inline, args, &mut index)?;
                let Some(length) = QuoteLength::from_id(value) else {
                    return Err(CliError::new(format!(
                        "invalid quote length '{value}' (expected short, medium or long)"
                    )));
                };
                cli.quote = Some(length);
                cli.mode = Some(Mode::Quote);
            }
            _ => {
                if arg.starts_with('-') && arg != "-" {
                    return Err(CliError::new(format!("unknown option '{arg}'")));
                }
                return Err(CliError::new(format!("unexpected argument '{arg}'")));
            }
        }
    }
    if cli.text.is_some() && cli.file.is_some() {
        return Err(CliError::new(
            "options '--text' and '--file' cannot be combined",
        ));
    }
    Ok(cli)
}

fn list<T: fmt::Display>(items: impl Iterator<Item = T>) -> String {
    items
        .map(|item| item.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn reject_value(arg: &str, name: &str, inline: Option<&str>) -> Result<(), CliError> {
    if inline.is_some() {
        return Err(CliError::new(format!(
            "option '{name}' does not take a value (got '{arg}')"
        )));
    }
    Ok(())
}

fn take_value<'a>(
    name: &str,
    inline: Option<&'a str>,
    args: &'a [String],
    index: &mut usize,
) -> Result<&'a str, CliError> {
    let value = match inline {
        Some(value) => Some(value),
        None => {
            let next = args.get(*index).map(String::as_str);
            match next {
                Some(value) if !value.starts_with('-') || value == "-" => {
                    *index += 1;
                    Some(value)
                }
                _ => None,
            }
        }
    };
    match value {
        Some(value) if !value.is_empty() => Ok(value),
        _ => Err(CliError::new(format!("option '{name}' requires a value"))),
    }
}

pub fn version_text() -> String {
    format!("key {}", env!("CARGO_PKG_VERSION"))
}

pub const HELP: &str = "\
key — a tiny, beautiful typing trainer for the terminal

Usage:
  key [options]

Modes:
  time     type as many words as you can before the clock runs out
  words    complete a fixed number of words
  quote    type a passage from a short, medium or long collection

Options:
  -h, --help             show this help and exit
  -V, --version          print the version and exit
      --themes           list the built-in colour themes
      --theme <name>     start with this theme (default: mocha)
      --mode <mode>      time, words or quote (default: time)
      --time <seconds>   timed test length: 15, 30, 60 or 120 (selects time)
      --words <count>    word test length: 10, 25, 50 or 100 (selects words)
      --quote <length>   quote length: short, medium or long (selects quote)
      --punctuation      add punctuation and capitals to generated tests
      --numbers          mix numbers into generated tests
      --live-stats       show live wpm and accuracy while typing (default)
      --no-live-stats    hide live wpm and accuracy while typing
      --animations       enable subtle motion (default)
      --no-animations    disable the brand blink and liquid caret
      --text <text>      custom text (printable ASCII; starts immediately)
      --file <path>      practice text from a file, or '-' for stdin
      --no-save          do not write config or history in this session

Keys:
  home      enter start · tab/←→ mode · ↑↓ option · t/p/n/s toggles
            a stats · ? help · paste custom text
  typing    type to start · backspace fix · ^w clear word · tab new · esc home
  results   enter/tab next test · esc home
  stats     esc home · ctrl+c quit
  anywhere  ^T theme · ^P punct · ^N numbers · ^L stats · ^C quit
  in help   esc, enter or ? to close

Files:
  config    $XDG_CONFIG_HOME/key/config     (~/.config/key/config)
  history   $XDG_DATA_HOME/key/history.tsv  (~/.local/share/key/history.tsv)

Command-line flags apply to this session only. Changing a setting inside the
app saves only that in-app change, never the command-line overrides.
";

pub fn help_text() -> &'static str {
    HELP
}

/// `--themes` output. When `colored` is true (stdout is a terminal) each row
/// gets an accent-coloured dot; plain output is safe to pipe or save.
pub fn themes_text(colored: bool) -> String {
    let width = THEMES.iter().map(|theme| theme.id.len()).max().unwrap_or(0);
    let mut out = String::from("themes\n");
    for theme in THEMES {
        if colored {
            out.push_str("  ");
            if let Color::Rgb(r, g, b) = theme.accent {
                out.push_str(&format!("\x1b[38;2;{r};{g};{b}m●\x1b[0m "));
            } else {
                out.push_str("● ");
            }
            out.push_str(&format!(
                "{:<width$}  {}\n",
                theme.id,
                theme.label,
                width = width
            ));
        } else {
            out.push_str(&format!(
                "  {:<width$}  {}\n",
                theme.id,
                theme.label,
                width = width
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn empty_arguments_produce_defaults() {
        let cli = parse(&[]).unwrap();
        assert_eq!(cli, Cli::default());
        assert!(!cli.no_save);
        assert!(!cli.help && !cli.version && !cli.themes);
    }

    #[test]
    fn value_flags_accept_space_and_equals_forms() {
        let spaced = parse(&args(&[
            "--theme", "nord", "--mode", "words", "--words", "50", "--quote", "long", "--time",
            "60",
        ]))
        .unwrap();
        assert_eq!(spaced.theme.as_deref(), Some("nord"));
        assert_eq!(spaced.mode, Some(Mode::Time));
        assert_eq!(spaced.words, Some(50));
        assert_eq!(spaced.quote, Some(QuoteLength::Long));
        assert_eq!(spaced.time, Some(60));

        let inline = parse(&args(&[
            "--theme=rosepine",
            "--mode=quote",
            "--quote=medium",
            "--time=15",
        ]))
        .unwrap();
        assert_eq!(inline.theme.as_deref(), Some("rosepine"));
        assert_eq!(inline.mode, Some(Mode::Time));
        assert_eq!(inline.time, Some(15));
        assert_eq!(inline.quote, Some(QuoteLength::Medium));
    }

    #[test]
    fn selecting_a_length_also_selects_its_mode_last_one_wins() {
        let cli = parse(&args(&["--words", "25"])).unwrap();
        assert_eq!(cli.mode, Some(Mode::Words));
        assert_eq!(cli.words, Some(25));

        let cli = parse(&args(&["--quote", "short"])).unwrap();
        assert_eq!(cli.mode, Some(Mode::Quote));
        assert_eq!(cli.quote, Some(QuoteLength::Short));

        let cli = parse(&args(&["--time", "120"])).unwrap();
        assert_eq!(cli.mode, Some(Mode::Time));
        assert_eq!(cli.time, Some(120));

        // An explicit --mode is honoured in argument order.
        let cli = parse(&args(&["--words", "10", "--mode", "quote"])).unwrap();
        assert_eq!(cli.mode, Some(Mode::Quote));
        assert_eq!(cli.words, Some(10));

        let cli = parse(&args(&["--mode", "quote", "--words", "10"])).unwrap();
        assert_eq!(cli.mode, Some(Mode::Words));
        assert_eq!(cli.words, Some(10));
    }

    #[test]
    fn boolean_flags_and_no_save_parse() {
        let cli = parse(&args(&[
            "--punctuation",
            "--numbers",
            "--live-stats",
            "--no-save",
            "--no-animations",
        ]))
        .unwrap();
        assert_eq!(cli.punctuation, Some(true));
        assert_eq!(cli.numbers, Some(true));
        assert_eq!(cli.live_stats, Some(true));
        assert_eq!(cli.animations, Some(false));
        assert!(cli.no_save);

        // Last flag wins for opposing live-stats switches.
        let off = parse(&args(&["--live-stats", "--no-live-stats"])).unwrap();
        assert_eq!(off.live_stats, Some(false));
        let on = parse(&args(&["--no-live-stats", "--live-stats"])).unwrap();
        assert_eq!(on.live_stats, Some(true));
    }

    #[test]
    fn custom_text_and_file_flags_parse_and_reject_conflicts() {
        let cli = parse(&args(&["--text", "  hello,   world!\nnext  "])).unwrap();
        assert_eq!(cli.text.as_deref(), Some("hello, world! next"));
        assert!(cli.file.is_none());

        let inline = parse(&args(&["--text=alpha beta"])).unwrap();
        assert_eq!(inline.text.as_deref(), Some("alpha beta"));

        let file = parse(&args(&["--file", "-"])).unwrap();
        assert_eq!(file.file, Some(PathBuf::from("-")));
        assert!(file.text.is_none());

        let err = parse(&args(&["--text", "one", "--file", "words.txt"])).unwrap_err();
        assert!(err.to_string().contains("cannot be combined"), "{err}");

        let err = parse(&args(&["--text", "héllo"])).unwrap_err();
        assert!(err.to_string().contains("ASCII"), "{err}");

        let err = parse(&args(&["--text", "   "])).unwrap_err();
        assert!(err.to_string().contains("empty"), "{err}");
    }

    #[test]
    fn informational_flags_parse() {
        let cli = parse(&args(&["-h"])).unwrap();
        assert!(cli.help);
        let cli = parse(&args(&["--help"])).unwrap();
        assert!(cli.help);
        let cli = parse(&args(&["-V"])).unwrap();
        assert!(cli.version);
        let cli = parse(&args(&["--version"])).unwrap();
        assert!(cli.version);
        let cli = parse(&args(&["--themes"])).unwrap();
        assert!(cli.themes);
    }

    #[test]
    fn values_are_normalised() {
        let cli = parse(&args(&[
            "--theme", " NORD ", "--mode", "WORDS", "--quote", "Long",
        ]))
        .unwrap();
        assert_eq!(cli.theme.as_deref(), Some("nord"));
        assert_eq!(cli.mode, Some(Mode::Quote));
        assert_eq!(cli.quote, Some(QuoteLength::Long));
    }

    #[test]
    fn unknown_and_malformed_arguments_are_rejected() {
        let err = parse(&args(&["--bogus"])).unwrap_err();
        assert!(
            err.to_string().contains("unknown option '--bogus'"),
            "{err}"
        );
        let err = parse(&args(&["--bogus=1"])).unwrap_err();
        assert!(
            err.to_string().contains("unknown option '--bogus=1'"),
            "{err}"
        );
        let err = parse(&args(&["words"])).unwrap_err();
        assert!(
            err.to_string().contains("unexpected argument 'words'"),
            "{err}"
        );
        let err = parse(&args(&["-x"])).unwrap_err();
        assert!(err.to_string().contains("unknown option '-x'"), "{err}");
        let err = parse(&args(&["-"])).unwrap_err();
        assert!(err.to_string().contains("unexpected argument '-'"), "{err}");
    }

    #[test]
    fn missing_or_empty_values_are_rejected() {
        for flag in [
            "--theme", "--mode", "--time", "--words", "--quote", "--text", "--file",
        ] {
            let err = parse(&args(&[flag])).unwrap_err();
            assert!(
                err.to_string()
                    .contains(&format!("option '{flag}' requires a value")),
                "{flag}: {err}"
            );
            let err = parse(&args(&[&format!("{flag}=")])).unwrap_err();
            assert!(
                err.to_string()
                    .contains(&format!("option '{flag}' requires a value")),
                "{flag}=: {err}"
            );
            let err = parse(&args(&[flag, "--help"])).unwrap_err();
            assert!(
                err.to_string()
                    .contains(&format!("option '{flag}' requires a value")),
                "{flag} --help: {err}"
            );
        }
    }

    #[test]
    fn flags_without_values_reject_inline_values() {
        for flag in [
            "--help",
            "--version",
            "--themes",
            "--no-save",
            "--punctuation",
            "--numbers",
            "--live-stats",
            "--no-live-stats",
            "--animations",
            "--no-animations",
        ] {
            let err = parse(&args(&[&format!("{flag}=yes")])).unwrap_err();
            assert!(
                err.to_string().contains("does not take a value"),
                "{flag}: {err}"
            );
        }
    }

    #[test]
    fn invalid_values_are_rejected_with_the_allowed_choices() {
        let err = parse(&args(&["--theme", "neon"])).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("unknown theme 'neon'"), "{msg}");
        for theme in THEMES {
            assert!(msg.contains(theme.id), "{msg}");
        }

        let err = parse(&args(&["--mode", "zen"])).unwrap_err();
        assert!(err.to_string().contains("invalid mode 'zen'"), "{err}");

        for bad in ["45", "abc", "-15", "0", "30s"] {
            let err = parse(&args(&["--time", bad])).unwrap_err();
            let msg = err.to_string();
            assert!(
                msg.contains("invalid time") || msg.contains("requires a value"),
                "{bad}: {msg}"
            );
            if bad == "45" || bad == "abc" {
                assert!(msg.contains("15, 30, 60, 120"), "{bad}: {msg}");
            }
        }

        for bad in ["26", "many", "0", "10.5"] {
            let err = parse(&args(&["--words", bad])).unwrap_err();
            let msg = err.to_string();
            assert!(
                msg.contains("invalid word count") || msg.contains("requires a value"),
                "{bad}: {msg}"
            );
            if bad == "26" || bad == "many" {
                assert!(msg.contains("10, 25, 50, 100"), "{bad}: {msg}");
            }
        }

        let err = parse(&args(&["--quote", "epic"])).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("invalid quote length 'epic'"), "{msg}");
        assert!(msg.contains("short, medium or long"), "{msg}");
    }

    #[test]
    fn apply_overrides_only_the_given_fields() {
        let mut config = Config {
            theme: "tokyo".into(),
            mode: Mode::Words,
            word_count: 50,
            punctuation: true,
            live_stats: false,
            ..Config::default()
        };

        let cli = parse(&args(&[
            "--theme",
            "dracula",
            "--time",
            "15",
            "--numbers",
            "--live-stats",
        ]))
        .unwrap();
        cli.apply(&mut config);
        assert_eq!(config.theme, "dracula");
        assert_eq!(config.mode, Mode::Time);
        assert_eq!(config.time_secs, 15);
        // Untouched by the command line, kept from the config.
        assert_eq!(config.word_count, 50);
        assert_eq!(config.quote_length, QuoteLength::Medium);
        assert!(config.punctuation);
        // Set by the command line.
        assert!(config.numbers);
        assert!(config.live_stats);
    }

    #[test]
    fn apply_with_no_flags_keeps_config_untouched() {
        let mut config = Config {
            theme: "everforest".into(),
            mode: Mode::Quote,
            quote_length: QuoteLength::Long,
            punctuation: true,
            numbers: true,
            live_stats: false,
            ..Config::default()
        };
        let before = config.clone();
        parse(&[]).unwrap().apply(&mut config);
        assert_eq!(config, before);
    }

    #[test]
    fn cli_overrides_do_not_touch_the_config_file() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("key-cli-test-{}-{}", std::process::id(), nanos));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config");
        let stored = Config {
            theme: "nord".into(),
            ..Config::default()
        };
        stored.save(&path).unwrap();
        let original_text = fs::read_to_string(&path).unwrap();

        let mut config = Config::load(&path);
        let cli = parse(&args(&[
            "--theme", "gruvbox", "--mode", "words", "--words", "100",
        ]))
        .unwrap();
        cli.apply(&mut config);
        assert_eq!(config.theme, "gruvbox");
        assert_eq!(config.mode, Mode::Words);
        assert_eq!(config.word_count, 100);
        // Loading and applying flags never writes.
        assert_eq!(fs::read_to_string(&path).unwrap(), original_text);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn help_documents_every_flag_and_control() {
        let help = help_text();
        for flag in [
            "--help",
            "-h",
            "--version",
            "-V",
            "--themes",
            "--theme",
            "--mode",
            "--time",
            "--words",
            "--quote",
            "--punctuation",
            "--numbers",
            "--live-stats",
            "--no-live-stats",
            "--no-animations",
            "--animations",
            "--text",
            "--file",
            "--no-save",
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "backspace",
            "^T",
            "^C",
        ] {
            assert!(help.contains(flag), "help is missing {flag:?}");
        }
        assert!(
            help.lines().all(|line| line.chars().count() <= 80),
            "help line too wide"
        );
        assert!(help.ends_with('\n'));
    }

    #[test]
    fn themes_text_lists_every_theme() {
        let plain = themes_text(false);
        assert!(
            !plain.contains('\x1b'),
            "plain output must not contain escapes"
        );
        assert!(plain.starts_with("themes\n"));
        for theme in THEMES {
            assert!(plain.contains(theme.id), "{}", theme.id);
            assert!(plain.contains(theme.label), "{}", theme.label);
        }
        // Columns line up: each id starts at the same column.
        let rows: Vec<&str> = plain.lines().skip(1).collect();
        assert_eq!(rows.len(), THEMES.len());
        let starts: Vec<usize> = rows
            .iter()
            .map(|row| row.find(|c: char| c.is_ascii_lowercase()).unwrap())
            .collect();
        assert!(starts.iter().all(|&s| s == starts[0]), "{starts:?}");

        let colored = themes_text(true);
        assert!(colored.contains("\x1b[38;2;"));
        assert!(colored.contains("\x1b[0m"));
        for theme in THEMES {
            assert!(colored.contains(theme.id), "{}", theme.id);
        }
    }

    #[test]
    fn version_text_names_the_program_and_version() {
        let text = version_text();
        assert_eq!(text, format!("key {}", env!("CARGO_PKG_VERSION")));
        assert!(text.starts_with("key "));
    }
}
