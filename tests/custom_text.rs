use std::path::Path;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use key::app::{App, Screen};
use key::cli;
use key::config::{Config, Paths};
use key::content::{Mode, Rng};
use key::history::History;

fn app() -> App {
    App::new(
        Config::default(),
        History::default(),
        Paths::in_dir(Path::new("/nonexistent-key-custom-it")),
        false,
        Rng::from_seed(77),
    )
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn type_text(app: &mut App, text: &str, base: Instant) {
    for (i, ch) in text.chars().enumerate() {
        app.handle_key(
            key(KeyCode::Char(ch)),
            base + Duration::from_millis(i as u64 * 60),
        );
    }
}

#[test]
fn pasted_text_normalizes_and_replays_until_leaving_home() {
    let mut app = app();
    let now = Instant::now();
    app.handle_paste("  alpha \n\t beta   gamma  ".to_owned(), now);
    assert_eq!(app.screen, Screen::Typing);
    let test = app.test.as_ref().unwrap();
    assert_eq!(test.settings.mode, Mode::Custom);
    assert_eq!(test.words, vec!["alpha", "beta", "gamma"]);
    assert_eq!(test.settings.descriptor(), "custom");

    type_text(&mut app, "alpha beta gamma", now);
    assert_eq!(app.screen, Screen::Results);
    assert_eq!(app.history.total(), 1);
    assert_eq!(app.history.records()[0].descriptor, "custom");

    // Tab replays the same custom text instead of generating a random test.
    app.handle_key(key(KeyCode::Tab), now);
    assert_eq!(app.screen, Screen::Typing);
    assert_eq!(
        app.test.as_ref().unwrap().words,
        vec!["alpha", "beta", "gamma"]
    );

    // Esc clears custom text, so Enter starts the configured test again.
    app.handle_key(key(KeyCode::Esc), now);
    assert_eq!(app.screen, Screen::Home);
    app.handle_key(key(KeyCode::Enter), now);
    assert_eq!(app.test.as_ref().unwrap().settings.mode, Mode::Time);
}

#[test]
fn malformed_paste_or_start_is_rejected_with_a_notice() {
    let mut app = app();
    let now = Instant::now();
    for (text, needle) in [
        ("   \n".to_owned(), "empty"),
        ("naïve".to_owned(), "ASCII"),
        ("bad\u{0007}bell".to_owned(), "control"),
    ] {
        app.handle_paste(text, now);
        assert_eq!(app.screen, Screen::Home);
        assert!(app.test.is_none());
        let notice = app.notice.as_deref().unwrap();
        assert!(notice.contains(needle), "{notice}");
    }

    // A valid paste replaces the custom-text error notice.
    app.handle_paste("ok".to_owned(), now);
    assert_eq!(app.screen, Screen::Typing);
    assert_eq!(app.test.as_ref().unwrap().words, vec!["ok"]);
    assert!(app.notice.is_none());
}

#[test]
fn pasting_during_a_running_test_is_rejected_without_replacing_it() {
    let mut app = app();
    let now = Instant::now();
    app.handle_paste("one two".to_owned(), now);
    app.handle_key(key(KeyCode::Char('o')), now);
    app.handle_paste("three four".to_owned(), now);
    assert_eq!(app.screen, Screen::Typing);
    assert_eq!(app.test.as_ref().unwrap().words, vec!["one", "two"]);
    assert!(app.notice.as_deref().unwrap().contains("before pasting"));
}

#[test]
fn pasting_from_results_or_stats_starts_a_new_custom_test() {
    let mut app = app();
    let now = Instant::now();
    app.handle_paste("alpha".to_owned(), now);
    type_text(&mut app, "alpha", now);
    assert_eq!(app.screen, Screen::Results);

    app.handle_paste("beta".to_owned(), now);
    assert_eq!(app.screen, Screen::Typing);
    assert_eq!(app.test.as_ref().unwrap().words, vec!["beta"]);

    app.handle_key(key(KeyCode::Esc), now);
    app.handle_key(key(KeyCode::Char('a')), now);
    assert_eq!(app.screen, Screen::Stats);
    app.handle_paste("gamma".to_owned(), now);
    assert_eq!(app.screen, Screen::Typing);
    assert_eq!(app.test.as_ref().unwrap().words, vec!["gamma"]);
}

#[test]
fn custom_tests_record_weak_keys_and_backspace_does_not_erase_them() {
    let mut app = app();
    let now = Instant::now();
    app.start_custom_test("alpha beta").unwrap();

    // Mistype the first 'a' as 'x', fix it with backspace, then type cleanly.
    app.handle_key(key(KeyCode::Char('x')), now);
    app.handle_key(key(KeyCode::Backspace), now + Duration::from_millis(50));
    type_text(&mut app, "alpha beta", now + Duration::from_millis(100));
    assert_eq!(app.screen, Screen::Results);

    let result = &app.results.as_ref().unwrap().result;
    assert_eq!(result.descriptor, "custom");
    assert_eq!(result.weak_keys, vec![('a', 1)]);
    assert_eq!(result.incorrect_keys, 1);
    assert!(result.accuracy < 100.0);
}

#[test]
fn cli_custom_text_parsing_normalizes_and_rejects_unicode() {
    let args = ["--text", "  hello,   world!\nnext  "]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let parsed = cli::parse(&args).unwrap();
    assert_eq!(parsed.text.as_deref(), Some("hello, world! next"));

    let args = ["--file", "-"]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let parsed = cli::parse(&args).unwrap();
    assert_eq!(parsed.file.as_deref(), Some(Path::new("-")));

    let args = ["--text", "héllo"]
        .into_iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert!(cli::parse(&args).is_err());
}
