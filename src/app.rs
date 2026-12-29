//! Application state machine: home, typing and results screens.

use std::time::Instant;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::config::{Config, Paths};
use crate::content::{
    GeneratedTest, Mode, QuoteLength, Rng, TIME_OPTIONS, WORD_OPTIONS, custom_words, generate,
};
use crate::engine::{TestResult, TypingTest};
use crate::history::{History, Record};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Typing,
    Results,
    Stats,
}

#[derive(Clone, Debug)]
pub struct ResultsView {
    pub result: TestResult,
    pub is_personal_best: bool,
    pub previous_best: Option<f64>,
    /// Number of recorded tests for this descriptor, including this one.
    pub tests_for_mode: usize,
}

pub struct App {
    pub config: Config,
    /// Configuration as stored on disk. CLI overrides change `config` for the
    /// session only; in-app changes are mirrored here before saving.
    base_config: Config,
    pub history: History,
    pub paths: Paths,
    pub screen: Screen,
    pub test: Option<TypingTest>,
    pub results: Option<ResultsView>,
    pub show_help: bool,
    pub should_quit: bool,
    pub dirty: bool,
    /// When set, starting a test replays this custom word list (Tab restarts).
    custom_text: Option<Vec<String>>,
    /// Last persistence or input error, shown on the bottom row.
    pub notice: Option<String>,
    /// True when the terminal should use the 256-colour theme mapping.
    pub colors_256: bool,
    persist: bool,
    rng: Rng,
    last_timer_label: Option<String>,
}

impl App {
    pub fn new(config: Config, history: History, paths: Paths, persist: bool, rng: Rng) -> Self {
        let base = config.clone();
        Self::new_with_base(config, base, history, paths, persist, rng)
    }

    /// Construct with a separate persisted baseline so CLI flags can overlay
    /// the session without being written back by unrelated in-app changes.
    pub fn new_with_base(
        mut config: Config,
        mut base_config: Config,
        history: History,
        paths: Paths,
        persist: bool,
        rng: Rng,
    ) -> Self {
        config.sanitize();
        base_config.sanitize();
        Self {
            config,
            base_config,
            history,
            paths,
            screen: Screen::Home,
            test: None,
            results: None,
            show_help: false,
            should_quit: false,
            dirty: true,
            custom_text: None,
            notice: None,
            colors_256: false,
            persist,
            rng,
            last_timer_label: None,
        }
    }

    /// The mode key used for personal bests on the home screen.
    pub fn current_descriptor(&self) -> String {
        self.config.settings().descriptor()
    }

    /// True while a timed test is counting down or a subtle animation
    /// is active. Kept to a 100ms cadence by the main loop.
    pub fn needs_tick(&self) -> bool {
        self.test.as_ref().is_some_and(TypingTest::is_running)
            || (self.config.animations
                && (matches!(self.screen, Screen::Typing)
                    || (matches!(self.screen, Screen::Home) && !self.show_help)))
    }

    /// Generate a fresh test from the current config and switch to it.
    pub fn start_test(&mut self) {
        self.config.sanitize();
        let mut settings = self.config.settings();
        let generated = if let Some(words) = &self.custom_text {
            settings.mode = Mode::Custom;
            settings.punctuation = false;
            settings.numbers = false;
            GeneratedTest {
                words: words.clone(),
                quote: None,
            }
        } else {
            generate(&settings, &mut self.rng)
        };
        self.test = Some(TypingTest::new(settings, generated));
        self.results = None;
        self.show_help = false;
        self.screen = Screen::Typing;
        self.last_timer_label = None;
        self.dirty = true;
    }

    /// Start a one-off test from pasted/CLI custom text. Rejects empty or
    /// non-ASCII input with a notice instead of starting a broken test.
    pub fn start_custom_test(&mut self, text: &str) -> Result<(), String> {
        match custom_words(text) {
            Ok(words) => {
                self.custom_text = Some(words);
                if self
                    .notice
                    .as_deref()
                    .is_some_and(|note| note.starts_with("custom text:"))
                {
                    self.notice = None;
                }
                self.start_test();
                Ok(())
            }
            Err(err) => {
                self.notice = Some(format!("custom text: {err}"));
                self.dirty = true;
                Err(err)
            }
        }
    }

    /// Bracketed paste: paste starts a custom test from home or results.
    pub fn handle_paste(&mut self, text: String, _now: Instant) {
        if self.screen == Screen::Typing {
            self.notice = Some("finish or leave the current test before pasting".to_owned());
            self.dirty = true;
            return;
        }
        if self.show_help {
            self.show_help = false;
        }
        let _ = self.start_custom_test(&text);
    }

    pub fn abort_to_home(&mut self) {
        self.test = None;
        self.results = None;
        self.custom_text = None;
        self.show_help = false;
        self.screen = Screen::Home;
        self.last_timer_label = None;
        self.dirty = true;
    }

    /// Text for the right side of the typing header: countdown for timed
    /// tests, completed/total words for words and quote tests.
    pub fn timer_label(&self, now: Instant) -> String {
        let Some(test) = &self.test else {
            return String::new();
        };
        if let Some(remaining) = test.remaining(now) {
            let secs = remaining.as_secs_f64().ceil() as u64;
            format!("{:02}:{:02}", secs / 60, secs % 60)
        } else {
            format!("{}/{}", test.current, test.words.len())
        }
    }

    pub fn tick(&mut self, now: Instant) {
        let finished = if let Some(test) = &mut self.test {
            test.update(now) || test.finished()
        } else {
            false
        };
        if finished {
            self.finish_test(now);
        }
        let label = if self.test.is_some() {
            Some(self.timer_label(now))
        } else {
            None
        };
        if label != self.last_timer_label {
            self.last_timer_label = label;
            self.dirty = true;
        }
        // Gentle animation (home pulse / liquid typing caret).
        if self.config.animations
            && ((matches!(self.screen, Screen::Home) && !self.show_help)
                || matches!(self.screen, Screen::Typing))
        {
            self.dirty = true;
        }
    }

    fn finish_test(&mut self, _now: Instant) {
        let Some(test) = &mut self.test else {
            return;
        };
        let Some(result) = test.take_result() else {
            return;
        };
        let descriptor = result.descriptor.clone();
        let previous_best = self.history.best(&descriptor);
        let is_personal_best = match previous_best {
            Some(best) => result.wpm > best + 1e-9,
            None => true,
        };
        let record = Record::from_result(&result);
        self.history.push(record.clone());
        if self.persist {
            match History::append_to(&self.paths.history, &record) {
                Ok(()) => {
                    if self
                        .notice
                        .as_deref()
                        .is_some_and(|note| note.starts_with("history:"))
                    {
                        self.notice = None;
                    }
                }
                Err(err) => {
                    self.notice = Some(format!(
                        "history: could not save {}: {err}",
                        self.paths.history.display()
                    ));
                }
            }
        }
        let tests_for_mode = self.history.count(&descriptor);
        self.results = Some(ResultsView {
            result,
            is_personal_best,
            previous_best,
            tests_for_mode,
        });
        self.test = None;
        self.screen = Screen::Results;
        self.last_timer_label = None;
        self.dirty = true;
    }

    fn save_config(&mut self) {
        if self.persist {
            match self.base_config.save(&self.paths.config) {
                Ok(()) => {
                    if self
                        .notice
                        .as_deref()
                        .is_some_and(|note| note.starts_with("config:"))
                    {
                        self.notice = None;
                    }
                }
                Err(err) => {
                    self.notice = Some(format!(
                        "config: could not save {}: {err}",
                        self.paths.config.display()
                    ));
                }
            }
        }
    }

    fn change_mode(&mut self, step: isize) {
        let len = Mode::ALL.len() as isize;
        let next = (self.config.mode.index() as isize + step).rem_euclid(len) as usize;
        let mode = Mode::from_index(next);
        if self.config.mode != mode {
            self.config.mode = mode;
            self.base_config.mode = mode;
            self.save_config();
            self.dirty = true;
        }
    }

    fn change_option(&mut self, step: isize) {
        match self.config.mode {
            Mode::Time => {
                let current = TIME_OPTIONS
                    .iter()
                    .position(|&v| v == self.config.time_secs)
                    .unwrap_or(1) as isize;
                let next = (current + step).rem_euclid(TIME_OPTIONS.len() as isize) as usize;
                self.config.time_secs = TIME_OPTIONS[next];
                self.base_config.time_secs = TIME_OPTIONS[next];
            }
            Mode::Words => {
                let current = WORD_OPTIONS
                    .iter()
                    .position(|&v| v == self.config.word_count)
                    .unwrap_or(1) as isize;
                let next = (current + step).rem_euclid(WORD_OPTIONS.len() as isize) as usize;
                self.config.word_count = WORD_OPTIONS[next];
                self.base_config.word_count = WORD_OPTIONS[next];
            }
            Mode::Quote => {
                let current = self.config.quote_length.index() as isize;
                let next = (current + step).rem_euclid(QuoteLength::ALL.len() as isize) as usize;
                let length = QuoteLength::from_index(next);
                self.config.quote_length = length;
                self.base_config.quote_length = length;
            }
            Mode::Custom => {}
        }
        self.save_config();
        self.dirty = true;
    }

    fn toggle_punctuation(&mut self) {
        self.config.punctuation = !self.config.punctuation;
        self.base_config.punctuation = self.config.punctuation;
        self.save_config();
        self.dirty = true;
    }

    fn toggle_numbers(&mut self) {
        self.config.numbers = !self.config.numbers;
        self.base_config.numbers = self.config.numbers;
        self.save_config();
        self.dirty = true;
    }

    fn toggle_live_stats(&mut self) {
        self.config.live_stats = !self.config.live_stats;
        self.base_config.live_stats = self.config.live_stats;
        self.save_config();
        self.dirty = true;
    }

    fn cycle_theme(&mut self) {
        self.config.cycle_theme();
        self.base_config.theme = self.config.theme.clone();
        self.save_config();
        self.dirty = true;
    }

    /// Handle one key press. Release events are ignored.
    pub fn handle_key(&mut self, key: KeyEvent, now: Instant) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let code = key.code;

        // Global shortcuts.
        if ctrl && let KeyCode::Char(ch) = code {
            match ch.to_ascii_lowercase() {
                'c' => {
                    self.should_quit = true;
                    self.dirty = true;
                    return;
                }
                't' => {
                    self.cycle_theme();
                    return;
                }
                'p' => {
                    self.toggle_punctuation();
                    return;
                }
                'n' => {
                    self.toggle_numbers();
                    return;
                }
                'l' => {
                    self.toggle_live_stats();
                    return;
                }
                _ => {}
            }
        }
        // Alt/Meta combinations are reserved by the terminal and never type.
        if alt {
            return;
        }

        match self.screen {
            Screen::Home => self.handle_home_key(code, ctrl),
            Screen::Typing => self.handle_typing_key(code, ctrl, now),
            Screen::Results => self.handle_results_key(code, ctrl),
            Screen::Stats => self.handle_stats_key(code, ctrl),
        }
    }

    fn handle_home_key(&mut self, code: KeyCode, ctrl: bool) {
        if ctrl {
            return;
        }
        if self.show_help {
            match code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?') => {
                    self.show_help = false;
                    self.dirty = true;
                }
                _ => {}
            }
            return;
        }
        match code {
            KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
                self.should_quit = true;
                self.dirty = true;
            }
            KeyCode::Enter => self.start_test(),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('H') | KeyCode::BackTab => {
                self.change_mode(-1)
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('L') | KeyCode::Tab => {
                self.change_mode(1)
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => self.change_option(-1),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => self.change_option(1),
            // Simple home-only shortcuts (no Ctrl needed).
            KeyCode::Char('t') | KeyCode::Char('T') => self.cycle_theme(),
            KeyCode::Char('p') | KeyCode::Char('P') => self.toggle_punctuation(),
            KeyCode::Char('n') | KeyCode::Char('N') => self.toggle_numbers(),
            KeyCode::Char('s') | KeyCode::Char('S') => self.toggle_live_stats(),
            KeyCode::Char('a') | KeyCode::Char('A') => {
                self.screen = Screen::Stats;
                self.show_help = false;
                self.dirty = true;
            }
            KeyCode::Char('?') => {
                self.show_help = true;
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn handle_typing_key(&mut self, code: KeyCode, ctrl: bool, now: Instant) {
        if ctrl {
            match code {
                KeyCode::Backspace | KeyCode::Char('w') | KeyCode::Char('W') => {
                    if let Some(test) = &mut self.test {
                        test.clear_word(now);
                        self.dirty = true;
                    }
                    self.finish_if_done(now);
                }
                _ => {}
            }
            return;
        }
        match code {
            KeyCode::Esc => self.abort_to_home(),
            KeyCode::Tab => self.start_test(),
            KeyCode::Backspace => {
                if let Some(test) = &mut self.test {
                    test.backspace(now);
                    self.dirty = true;
                }
                self.finish_if_done(now);
            }
            KeyCode::Char(' ') => {
                if let Some(test) = &mut self.test {
                    test.press_space(now);
                }
                self.dirty = true;
                self.finish_if_done(now);
            }
            KeyCode::Char(ch) => {
                if let Some(test) = &mut self.test {
                    test.type_char(ch, now);
                }
                self.dirty = true;
                self.finish_if_done(now);
            }
            _ => {}
        }
    }

    fn finish_if_done(&mut self, now: Instant) {
        let finished = self.test.as_ref().is_some_and(TypingTest::finished);
        if finished {
            self.finish_test(now);
        }
    }

    fn handle_results_key(&mut self, code: KeyCode, ctrl: bool) {
        if ctrl {
            return;
        }
        match code {
            KeyCode::Tab | KeyCode::Enter => self.start_test(),
            KeyCode::Esc => self.abort_to_home(),
            _ => {}
        }
    }

    fn handle_stats_key(&mut self, code: KeyCode, ctrl: bool) {
        if ctrl {
            return;
        }
        match code {
            KeyCode::Esc => self.abort_to_home(),
            KeyCode::Tab | KeyCode::Enter => self.start_test(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(ch: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL)
    }

    fn app() -> App {
        App::new(
            Config::default(),
            History::default(),
            Paths::in_dir(std::path::Path::new("/nonexistent-key-test-dir")),
            false,
            Rng::from_seed(2024),
        )
    }

    #[test]
    fn home_starts_on_time_30_and_opens_typing() {
        let mut app = app();
        assert_eq!(app.screen, Screen::Home);
        assert_eq!(app.current_descriptor(), "time 30");
        app.handle_key(key(KeyCode::Enter), Instant::now());
        assert_eq!(app.screen, Screen::Typing);
        let test = app.test.as_ref().unwrap();
        assert_eq!(test.settings.mode, Mode::Time);
        assert_eq!(test.words.len(), crate::content::TIME_POOL_WORDS);
    }

    #[test]
    fn home_navigation_cycles_modes_and_options() {
        let mut app = app();
        let now = Instant::now();
        app.handle_key(key(KeyCode::Right), now);
        assert_eq!(app.config.mode, Mode::Words);
        app.handle_key(key(KeyCode::Down), now);
        assert_eq!(app.config.word_count, 50);
        app.handle_key(key(KeyCode::Up), now);
        assert_eq!(app.config.word_count, 25);
        app.handle_key(key(KeyCode::Up), now);
        assert_eq!(app.config.word_count, 10);
        app.handle_key(key(KeyCode::Left), now);
        assert_eq!(app.config.mode, Mode::Time);
        app.handle_key(key(KeyCode::Left), now);
        assert_eq!(app.config.mode, Mode::Quote);
        app.handle_key(key(KeyCode::Char('j')), now);
        assert_eq!(app.config.quote_length, QuoteLength::Long);
        app.handle_key(key(KeyCode::Char('k')), now);
        assert_eq!(app.config.quote_length, QuoteLength::Medium);
        app.handle_key(key(KeyCode::BackTab), now);
        assert_eq!(app.config.mode, Mode::Words);
        app.handle_key(key(KeyCode::Tab), now);
        assert_eq!(app.config.mode, Mode::Quote);
    }

    #[test]
    fn globals_toggle_theme_and_options() {
        let mut app = app();
        let now = Instant::now();
        let first = app.config.theme.clone();
        app.handle_key(ctrl('t'), now);
        assert_ne!(app.config.theme, first);
        app.handle_key(ctrl('p'), now);
        app.handle_key(ctrl('n'), now);
        app.handle_key(ctrl('l'), now);
        assert!(app.config.punctuation);
        assert!(app.config.numbers);
        assert!(!app.config.live_stats);
        assert_eq!(app.screen, Screen::Home);
    }

    #[test]
    fn help_overlay_captures_navigation_until_closed() {
        let mut app = app();
        let now = Instant::now();
        app.handle_key(key(KeyCode::Char('?')), now);
        assert!(app.show_help);
        app.handle_key(key(KeyCode::Right), now);
        assert_eq!(app.config.mode, Mode::Time, "mode changed behind help");
        app.handle_key(key(KeyCode::Esc), now);
        assert!(!app.show_help);
        assert_eq!(app.screen, Screen::Home);
        assert!(!app.should_quit);
        app.handle_key(key(KeyCode::Char('?')), now);
        app.handle_key(key(KeyCode::Enter), now);
        assert!(!app.show_help);
        assert_eq!(app.screen, Screen::Home, "enter on help must not start");
    }

    #[test]
    fn q_and_ctrl_c_quit_from_home() {
        let mut app = app();
        app.handle_key(key(KeyCode::Char('q')), Instant::now());
        assert!(app.should_quit);

        let mut app = self::app();
        app.handle_key(ctrl('c'), Instant::now());
        assert!(app.should_quit);
    }

    #[test]
    fn typing_a_preset_test_produces_results_and_history() {
        let mut app = app();
        app.config.mode = Mode::Words;
        app.config.word_count = 10;
        let now = Instant::now();
        app.handle_key(key(KeyCode::Enter), now);
        let words = app.test.as_ref().unwrap().words.clone();
        for (i, word) in words.iter().enumerate() {
            for ch in word.chars() {
                app.handle_key(
                    key(KeyCode::Char(ch)),
                    now + std::time::Duration::from_millis(i as u64 * 50),
                );
            }
            if i + 1 < words.len() {
                app.handle_key(
                    key(KeyCode::Char(' ')),
                    now + std::time::Duration::from_millis(i as u64 * 50 + 10),
                );
            }
        }
        assert_eq!(app.screen, Screen::Results);
        let results = app.results.as_ref().unwrap();
        assert!(results.is_personal_best);
        assert!(results.previous_best.is_none());
        assert_eq!(results.tests_for_mode, 1);
        assert!((results.result.accuracy - 100.0).abs() < 1e-9);
        assert_eq!(app.history.total(), 1);
        assert_eq!(app.history.count("words 10"), 1);
    }

    fn advance(app: &mut App, key: KeyEvent, now: Instant) {
        app.dirty = false;
        app.handle_key(key, now);
    }

    fn complete_current_words_test(app: &mut App, now: Instant) {
        let words = app.test.as_ref().unwrap().words.clone();
        let mut ms = 0u64;
        for (i, word) in words.iter().enumerate() {
            for ch in word.chars() {
                advance(
                    app,
                    key(KeyCode::Char(ch)),
                    now + std::time::Duration::from_millis(ms),
                );
                ms += 40;
            }
            if i + 1 < words.len() {
                advance(
                    app,
                    key(KeyCode::Char(' ')),
                    now + std::time::Duration::from_millis(ms),
                );
                ms += 40;
            }
        }
    }

    fn start_words_test(app: &mut App, now: Instant, count: usize) {
        app.config.mode = Mode::Words;
        app.config.word_count = count;
        advance(app, key(KeyCode::Enter), now);
    }

    #[test]
    fn results_navigation_restarts_and_returns_home() {
        let mut app = app();
        let now = Instant::now();
        start_words_test(&mut app, now, 10);
        complete_current_words_test(&mut app, now);
        assert_eq!(app.screen, Screen::Results);

        advance(&mut app, key(KeyCode::Tab), now);
        assert_eq!(app.screen, Screen::Typing);
        assert!(app.test.is_some());
        assert!(app.results.is_none());

        advance(&mut app, key(KeyCode::Esc), now);
        assert_eq!(app.screen, Screen::Home);
        assert!(app.test.is_none());

        // Enter on results also starts another test.
        advance(&mut app, key(KeyCode::Enter), now);
        complete_current_words_test(&mut app, now);
        assert_eq!(app.screen, Screen::Results);
        advance(&mut app, key(KeyCode::Enter), now);
        assert_eq!(app.screen, Screen::Typing);
    }

    #[test]
    fn second_slower_result_is_not_a_personal_best() {
        let mut app = app();
        let now = Instant::now();
        start_words_test(&mut app, now, 10);
        complete_current_words_test(&mut app, now);
        let first = app.results.as_ref().unwrap();
        assert!(first.is_personal_best);
        assert!(first.previous_best.is_none());

        // Pretend a much faster run already exists for this descriptor.
        app.history.push(Record {
            timestamp: 1,
            descriptor: "words 10".into(),
            wpm: 9999.0,
            raw: 9999.0,
            accuracy: 100.0,
            consistency: 100.0,
            duration_secs: 1.0,
            chars_correct: 10,
            chars_incorrect: 0,
            chars_extra: 0,
            chars_missed: 0,
            weak_keys: vec![],
        });
        advance(&mut app, key(KeyCode::Enter), now);
        complete_current_words_test(&mut app, now);
        let second = app.results.as_ref().unwrap();
        assert!(!second.is_personal_best);
        assert_eq!(second.previous_best, Some(9999.0));
        assert_eq!(second.tests_for_mode, 3);
    }

    #[test]
    fn first_result_sets_a_personal_best_with_no_previous_best() {
        let mut app = app();
        let now = Instant::now();
        start_words_test(&mut app, now, 10);
        complete_current_words_test(&mut app, now);
        let r = app.results.as_ref().unwrap();
        assert!(r.previous_best.is_none());
        assert!(r.is_personal_best);
        assert_eq!(r.tests_for_mode, 1);
    }

    #[test]
    fn typing_ctrl_shortcuts_do_not_insert_characters() {
        let mut app = app();
        let now = Instant::now();
        start_words_test(&mut app, now, 10);
        let target_first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
        advance(&mut app, key(KeyCode::Char(target_first)), now);
        let before = app.test.as_ref().unwrap().typed[0].clone();
        advance(&mut app, ctrl('l'), now);
        advance(&mut app, ctrl('p'), now);
        advance(&mut app, ctrl('t'), now);
        assert_eq!(app.test.as_ref().unwrap().typed[0], before);
        assert!(!app.config.live_stats);
        assert!(app.config.punctuation);
        // The running test keeps its original settings.
        assert!(!app.test.as_ref().unwrap().settings.punctuation);
        advance(&mut app, key(KeyCode::Tab), now);
        assert!(app.test.as_ref().unwrap().settings.punctuation);
    }

    #[test]
    fn backspace_clears_current_word_and_typing_digits_works() {
        let mut app = app();
        let now = Instant::now();
        app.config.mode = Mode::Words;
        app.config.word_count = 10;
        app.config.numbers = true;
        advance(&mut app, key(KeyCode::Enter), now);
        let first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
        advance(&mut app, key(KeyCode::Char(first)), now);
        advance(&mut app, key(KeyCode::Char(first)), now);
        advance(&mut app, ctrl('w'), now);
        assert!(app.test.as_ref().unwrap().typed[0].is_empty());
        advance(&mut app, key(KeyCode::Char(first)), now);
        assert_eq!(app.test.as_ref().unwrap().typed[0], first.to_string());
        advance(&mut app, key(KeyCode::Backspace), now);
        assert!(app.test.as_ref().unwrap().typed[0].is_empty());
    }

    #[test]
    fn timed_test_finishes_from_tick_and_records_history() {
        let mut app = app();
        app.config.mode = Mode::Time;
        app.config.time_secs = 15;
        let now = Instant::now();
        advance(&mut app, key(KeyCode::Enter), now);
        let first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
        advance(&mut app, key(KeyCode::Char(first)), now);
        assert!(app.needs_tick());
        app.tick(now + std::time::Duration::from_secs(14));
        assert_eq!(app.screen, Screen::Typing);
        assert_eq!(
            app.timer_label(now + std::time::Duration::from_secs(14)),
            "00:01"
        );
        app.tick(now + std::time::Duration::from_secs(15));
        assert_eq!(app.screen, Screen::Results);
        assert!(!app.needs_tick());
        let r = app.results.as_ref().unwrap();
        assert_eq!(r.result.descriptor, "time 15");
        assert_eq!(r.result.duration_secs, 15.0);
        assert_eq!(app.history.count("time 15"), 1);
    }

    #[test]
    fn time_up_finishes_when_backspace_or_clear_word_is_pressed() {
        for clear in [false, true] {
            let mut app = app();
            app.config.mode = Mode::Time;
            app.config.time_secs = 15;
            let now = Instant::now();
            advance(&mut app, key(KeyCode::Enter), now);
            let first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
            advance(&mut app, key(KeyCode::Char(first)), now);
            let expired = now + std::time::Duration::from_secs(15);
            if clear {
                advance(&mut app, ctrl('w'), expired);
            } else {
                advance(&mut app, key(KeyCode::Backspace), expired);
            }
            assert_eq!(app.screen, Screen::Results, "clear={clear}");
            assert!(app.test.is_none());
            assert!(app.results.is_some());
        }
    }

    #[test]
    fn tick_finishes_a_test_already_marked_finished() {
        let mut app = app();
        app.config.mode = Mode::Time;
        app.config.time_secs = 15;
        let now = Instant::now();
        advance(&mut app, key(KeyCode::Enter), now);
        let first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
        advance(&mut app, key(KeyCode::Char(first)), now);
        let expired = now + std::time::Duration::from_secs(15);
        assert!(app.test.as_mut().unwrap().update(expired));
        app.tick(expired);
        assert_eq!(app.screen, Screen::Results);
        assert!(app.test.is_none());
        assert!(app.results.is_some());
    }

    #[test]
    fn timer_label_counts_down_and_shows_progress() {
        let mut app = app();
        let now = Instant::now();
        app.config.mode = Mode::Time;
        app.config.time_secs = 30;
        advance(&mut app, key(KeyCode::Enter), now);
        assert_eq!(app.timer_label(now), "00:30");
        let first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
        advance(&mut app, key(KeyCode::Char(first)), now);
        assert_eq!(app.timer_label(now), "00:30");
        assert_eq!(
            app.timer_label(now + std::time::Duration::from_millis(1250)),
            "00:29"
        );

        let mut app = self::app();
        app.config.mode = Mode::Words;
        app.config.word_count = 10;
        advance(&mut app, key(KeyCode::Enter), now);
        assert_eq!(app.timer_label(now), "0/10");
        for (i, ch) in app.test.as_ref().unwrap().words[0]
            .clone()
            .chars()
            .enumerate()
        {
            advance(
                &mut app,
                key(KeyCode::Char(ch)),
                now + std::time::Duration::from_millis(i as u64),
            );
        }
        advance(
            &mut app,
            key(KeyCode::Char(' ')),
            now + std::time::Duration::from_millis(100),
        );
        assert_eq!(app.timer_label(now), "1/10");
    }

    #[test]
    fn tick_marks_dirty_when_the_clock_changes() {
        let mut app = app();
        let now = Instant::now();
        app.config.mode = Mode::Time;
        app.config.time_secs = 30;
        advance(&mut app, key(KeyCode::Enter), now);
        let first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
        advance(&mut app, key(KeyCode::Char(first)), now);
        app.tick(now);
        app.dirty = false;
        app.tick(now + std::time::Duration::from_millis(1100));
        assert!(app.dirty, "countdown changed");
    }

    #[test]
    fn persistence_writes_config_changes_and_results() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("key-app-test-{}-{}", std::process::id(), nanos));
        fs::create_dir_all(&dir).unwrap();
        let paths = Paths::in_dir(&dir);
        let mut app = App::new(
            Config::default(),
            History::default(),
            paths.clone(),
            true,
            Rng::from_seed(7),
        );
        let now = Instant::now();
        advance(&mut app, ctrl('n'), now);
        assert!(paths.config.exists());
        assert!(Config::load(&paths.config).numbers);

        advance(&mut app, key(KeyCode::Right), now); // time -> words
        advance(&mut app, key(KeyCode::Up), now); // 25 -> 10 words
        assert_eq!(app.config.mode, Mode::Words);
        assert_eq!(app.config.word_count, 10);
        advance(&mut app, key(KeyCode::Enter), now);
        complete_current_words_test(&mut app, now);
        assert_eq!(app.screen, Screen::Results);

        let reloaded = History::load(&paths.history);
        assert_eq!(reloaded.total(), 1);
        assert_eq!(reloaded.count("words 10 +numbers"), 1);
        assert_eq!(reloaded.records()[0].descriptor, "words 10 +numbers");
        let saved = Config::load(&paths.config);
        assert_eq!(saved.mode, Mode::Words);
        assert_eq!(saved.word_count, 10);

        // Restarting the app picks up the stored config and history.
        let history = History::load(&paths.history);
        let config = Config::load(&paths.config);
        let app2 = App::new(config, history, paths, true, Rng::from_seed(8));
        assert_eq!(app2.config.mode, Mode::Words);
        assert_eq!(
            app2.history.best("words 10 +numbers").map(|v| v.round()),
            Some(app.results.as_ref().unwrap().result.wpm.round())
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_is_not_written_when_persistence_is_disabled() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "key-app-nopersist-{}-{}",
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        let paths = Paths::in_dir(&dir);
        let mut app = App::new(
            Config::default(),
            History::default(),
            paths.clone(),
            false,
            Rng::from_seed(1),
        );
        let now = Instant::now();
        advance(&mut app, ctrl('t'), now);
        start_words_test(&mut app, now, 10);
        complete_current_words_test(&mut app, now);
        assert_eq!(app.screen, Screen::Results);
        assert!(!paths.config.exists());
        assert!(!paths.history.exists());
        assert_eq!(app.history.total(), 1, "in-memory history still updates");
        fs::remove_dir_all(&dir).unwrap();
    }

    fn temp_paths(tag: &str) -> (std::path::PathBuf, Paths) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("key-app-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        (dir.clone(), Paths::in_dir(&dir))
    }

    #[test]
    fn cli_overrides_stay_session_only_while_in_app_changes_persist() {
        let (dir, paths) = temp_paths("overlay");
        let base = Config::default();
        let mut session = base.clone();
        session.theme = "nord".into();
        session.numbers = true;
        session.live_stats = false;
        let mut app = App::new_with_base(
            session,
            base,
            History::default(),
            paths.clone(),
            true,
            Rng::from_seed(3),
        );
        let now = Instant::now();
        // In-app change: toggle numbers back off. Only that in-app change is
        // saved; the CLI theme and live-stats overrides must not leak to disk.
        advance(&mut app, ctrl('n'), now);
        assert!(!app.config.numbers);
        let saved = Config::load(&paths.config);
        assert_eq!(saved.theme, "mocha");
        assert!(saved.live_stats);
        assert!(!saved.numbers);

        // Cycling the theme is an in-app change and persists the new theme.
        advance(&mut app, ctrl('t'), now);
        let saved = Config::load(&paths.config);
        assert_ne!(saved.theme, "nord");
        assert!(saved.live_stats);
        assert_eq!(app.config.theme, saved.theme);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn custom_text_runs_repeats_on_tab_and_clears_on_home() {
        let mut app = app();
        let now = Instant::now();
        app.start_custom_test("  alpha   beta  ").unwrap();
        assert_eq!(app.screen, Screen::Typing);
        let test = app.test.as_ref().unwrap();
        assert_eq!(test.settings.mode, Mode::Custom);
        assert_eq!(test.words, vec!["alpha", "beta"]);
        assert_eq!(test.settings.descriptor(), "custom");

        for (i, ch) in "ab".chars().enumerate() {
            advance(
                &mut app,
                key(KeyCode::Char(ch)),
                now + std::time::Duration::from_millis(i as u64 * 100),
            );
        }
        advance(
            &mut app,
            key(KeyCode::Char(' ')),
            now + std::time::Duration::from_millis(300),
        );
        for (i, ch) in "beta".chars().enumerate() {
            advance(
                &mut app,
                key(KeyCode::Char(ch)),
                now + std::time::Duration::from_millis(400 + i as u64 * 100),
            );
        }
        assert_eq!(app.screen, Screen::Results);
        assert_eq!(app.history.total(), 1);
        assert_eq!(app.history.records()[0].descriptor, "custom");

        // Tab/Enter on results replays the same custom text.
        advance(&mut app, key(KeyCode::Tab), now);
        assert_eq!(app.screen, Screen::Typing);
        assert_eq!(app.test.as_ref().unwrap().words, vec!["alpha", "beta"]);

        // Leaving clears custom mode so Enter starts a normal configured test.
        advance(&mut app, key(KeyCode::Esc), now);
        assert_eq!(app.screen, Screen::Home);
        advance(&mut app, key(KeyCode::Enter), now);
        assert_eq!(app.test.as_ref().unwrap().settings.mode, Mode::Time);
    }

    #[test]
    fn paste_starts_custom_test_and_rejects_bad_or_in_test_paste() {
        let mut app = app();
        let now = Instant::now();
        app.handle_paste("  one   two ".to_owned(), now);
        assert_eq!(app.screen, Screen::Typing);
        assert_eq!(app.test.as_ref().unwrap().words, vec!["one", "two"]);

        // Pastes during a running test are rejected with a visible notice.
        app.handle_paste("other".to_owned(), now);
        assert_eq!(app.screen, Screen::Typing);
        assert_eq!(app.test.as_ref().unwrap().words, vec!["one", "two"]);
        assert!(app.notice.as_deref().unwrap().contains("before pasting"));

        let mut app = self::app();
        app.handle_paste("héllo".to_owned(), now);
        assert_eq!(app.screen, Screen::Home);
        assert!(app.notice.as_deref().unwrap().contains("ASCII"));
        assert!(app.test.is_none());

        // A valid paste clears the previous custom-text notice.
        app.handle_paste("ok".to_owned(), now);
        assert!(app.notice.is_none());
        assert_eq!(app.screen, Screen::Typing);
    }

    #[test]
    fn animations_off_disables_idle_ticks_and_static_caret_still_works() {
        let mut app = app();
        app.config.animations = false;
        assert!(!app.needs_tick());
        app.start_test();
        assert!(!app.needs_tick());
        app.config.mode = Mode::Time;
        app.start_test();
        let first = app.test.as_ref().unwrap().words[0].chars().next().unwrap();
        app.handle_key(key(KeyCode::Char(first)), Instant::now());
        assert!(app.needs_tick(), "running timed test still needs ticks");
        app.tick(Instant::now());
        app.dirty = false;
        app.tick(Instant::now());
        assert!(!app.dirty, "no animation dirtying without animations");
    }

    #[test]
    fn oversized_key_bindings_are_ignored_on_results() {
        let mut app = app();
        let now = Instant::now();
        start_words_test(&mut app, now, 10);
        complete_current_words_test(&mut app, now);
        advance(&mut app, key(KeyCode::Char('x')), now);
        assert_eq!(app.screen, Screen::Results);
        advance(&mut app, ctrl('c'), now);
        assert!(app.should_quit);
    }
}
