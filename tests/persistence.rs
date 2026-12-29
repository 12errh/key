use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use key::app::{App, Screen};
use key::config::{Config, Paths};
use key::content::{Mode, Rng};
use key::history::{History, Record};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "key-persist-it-{}-{}-{}",
        tag,
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(ch: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL)
}

fn type_text(app: &mut App, text: &str, base: Instant) {
    for (i, ch) in text.chars().enumerate() {
        app.handle_key(
            key(KeyCode::Char(ch)),
            base + Duration::from_millis(i as u64 * 60),
        );
    }
}

fn sample(descriptor: &str, wpm: f64) -> Record {
    Record {
        timestamp: 1_700_000_000,
        descriptor: descriptor.to_owned(),
        wpm,
        raw: wpm + 4.0,
        accuracy: 97.0,
        consistency: 80.0,
        duration_secs: 30.0,
        chars_correct: 120,
        chars_incorrect: 2,
        chars_extra: 1,
        chars_missed: 1,
        weak_keys: vec![('e', 2)],
    }
}

#[test]
fn config_round_trips_all_fields_and_reports_unreadable_paths() {
    let dir = temp_dir("config");
    let path = dir.join("nested").join("config");
    let config = Config {
        theme: "nord".into(),
        mode: Mode::Words,
        word_count: 100,
        punctuation: true,
        numbers: true,
        live_stats: false,
        animations: false,
        ..Config::default()
    };
    config.save(&path).unwrap();
    let (loaded, notice) = Config::load_checked(&path);
    assert!(notice.is_none());
    assert_eq!(loaded, config);

    let (fallback, notice) = Config::load_checked(&dir);
    assert_eq!(fallback, Config::default());
    assert!(
        notice.is_some(),
        "reading a directory should report an error"
    );
    assert!(notice.unwrap().contains("could not read config"));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn history_round_trips_weak_keys_and_tolerates_legacy_files() {
    let dir = temp_dir("history");
    let path = dir.join("history.tsv");
    let legacy = "1700000000\twords 25\t60.0\t65.0\t95.0\t80.0\t25.0\t120\t4\t1\t2\n";
    fs::write(&path, legacy).unwrap();
    let (loaded, notice) = History::load_checked(&path);
    assert!(notice.is_none());
    assert_eq!(loaded.total(), 1);
    assert!(loaded.records()[0].weak_keys.is_empty());

    History::append_to(&path, &sample("words 25", 75.0)).unwrap();
    let reloaded = History::load(&path);
    assert_eq!(reloaded.total(), 2);
    assert_eq!(reloaded.records()[1].weak_keys, vec![('e', 2)]);
    assert_eq!(reloaded.best("words 25"), Some(75.0));

    let (empty, notice) = History::load_checked(&dir);
    assert_eq!(empty.total(), 0);
    assert!(notice.is_some());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn finished_custom_test_persists_history_and_weak_keys() {
    let dir = temp_dir("custom-e2e");
    let paths = Paths::in_dir(&dir);
    let mut app = App::new(
        Config::default(),
        History::default(),
        paths.clone(),
        true,
        Rng::from_seed(55),
    );
    let now = Instant::now();
    app.start_custom_test("alpha beta").unwrap();
    app.handle_key(key(KeyCode::Char('x')), now);
    app.handle_key(key(KeyCode::Backspace), now + Duration::from_millis(40));
    type_text(&mut app, "alpha beta", now + Duration::from_millis(80));
    assert_eq!(app.screen, Screen::Results);

    let reloaded = History::load(&paths.history);
    assert_eq!(reloaded.total(), 1);
    let record = &reloaded.records()[0];
    assert_eq!(record.descriptor, "custom");
    assert_eq!(record.weak_keys, vec![('a', 1)]);
    assert!(record.wpm > 0.0);

    // A second session sees the persisted personal best and stats.
    let mut app2 = App::new(
        Config::default(),
        History::load(&paths.history),
        paths.clone(),
        false,
        Rng::from_seed(56),
    );
    assert_eq!(app2.history.best("custom"), Some(record.wpm));
    app2.screen = Screen::Stats;
    assert_eq!(app2.history.weak_keys(1), vec![('a', 1)]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn no_save_never_writes_config_or_history() {
    let dir = temp_dir("no-save");
    let paths = Paths::in_dir(&dir);
    let mut app = App::new(
        Config::default(),
        History::default(),
        paths.clone(),
        false,
        Rng::from_seed(57),
    );
    let now = Instant::now();
    app.handle_key(ctrl('t'), now);
    app.start_custom_test("solo").unwrap();
    type_text(&mut app, "solo", now);
    assert_eq!(app.screen, Screen::Results);
    assert!(!paths.config.exists());
    assert!(!paths.history.exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cli_overrides_stay_session_only_while_in_app_edits_persist() {
    let dir = temp_dir("overlay");
    let paths = Paths::in_dir(&dir);
    let base = Config::default();
    let mut session = base.clone();
    session.theme = "nord".into();
    session.numbers = true;
    session.live_stats = false;
    session.animations = false;

    let mut app = App::new_with_base(
        session,
        base,
        History::default(),
        paths.clone(),
        true,
        Rng::from_seed(58),
    );
    let now = Instant::now();

    // Toggle numbers inside the app: only that field is persisted.
    app.handle_key(ctrl('n'), now);
    assert!(!app.config.numbers);
    let saved = Config::load(&paths.config);
    assert_eq!(saved.theme, "mocha");
    assert!(saved.live_stats);
    assert!(saved.animations);
    assert!(!saved.numbers);

    // Cycling the theme persists it without importing other CLI overrides.
    app.handle_key(ctrl('t'), now);
    let saved = Config::load(&paths.config);
    assert_ne!(saved.theme, "nord");
    assert!(saved.live_stats);
    assert!(saved.animations);
    assert!(!saved.numbers);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn persistence_errors_surface_as_notices_and_keep_the_session_running() {
    let dir = temp_dir("errors");
    let paths = Paths {
        config: dir.clone(),
        history: dir.clone(),
    };
    let mut app = App::new(
        Config::default(),
        History::default(),
        paths,
        true,
        Rng::from_seed(59),
    );
    let now = Instant::now();
    app.handle_key(ctrl('n'), now);
    let notice = app.notice.as_deref().unwrap();
    assert!(notice.contains("config: could not save"), "{notice}");

    // Finish a custom test even though history cannot be written.
    app.start_custom_test("ok").unwrap();
    type_text(&mut app, "ok", now);
    assert_eq!(app.screen, Screen::Results);
    let notice = app.notice.as_deref().unwrap();
    assert!(notice.contains("history: could not save"), "{notice}");
    assert_eq!(app.history.total(), 1, "in-memory result is still kept");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn config_and_history_paths_follow_xdg_environment() {
    // Paths::from_env is exercised indirectly by the CLI binary tests; here we
    // just verify the directory helper stays deterministic.
    let dir = temp_dir("paths");
    let paths = Paths::in_dir(Path::new(&dir));
    assert_eq!(paths.config, dir.join("config"));
    assert_eq!(paths.history, dir.join("history.tsv"));
    fs::remove_dir_all(&dir).unwrap();
}
