use std::path::Path;
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Color;

use key::app::{App, Screen};
use key::config::{Config, Paths};
use key::content::Rng;
use key::history::History;
use key::ui;

fn app(seed: u64) -> App {
    App::new(
        Config::default(),
        History::default(),
        Paths::in_dir(Path::new("/nonexistent-key-render-it")),
        false,
        Rng::from_seed(seed),
    )
}

fn render(app: &App, w: u16, h: u16) -> Buffer {
    let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
    ui::draw(&mut buf, app, Instant::now());
    buf
}

fn row_text(buf: &Buffer, y: u16) -> String {
    let mut out = String::new();
    for x in 0..buf.area.width {
        let symbol = buf[(x, y)].symbol();
        if symbol.is_empty() {
            out.push(' ');
        } else {
            out.push_str(symbol);
        }
    }
    out
}

fn screen_text(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| row_text(buf, y))
        .collect::<Vec<_>>()
        .join("\n")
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

fn finished_custom_app() -> App {
    let mut app = app(21);
    let now = Instant::now();
    app.start_custom_test("alpha beta").unwrap();
    app.handle_key(key(KeyCode::Char('x')), now);
    app.handle_key(key(KeyCode::Backspace), now + Duration::from_millis(50));
    type_text(&mut app, "alpha beta", now + Duration::from_millis(100));
    assert_eq!(app.screen, Screen::Results);
    app
}

#[test]
fn small_terminals_show_a_clear_warning() {
    let app = app(1);
    for (w, h) in [(59, 20), (60, 19), (10, 5)] {
        let buf = render(&app, w, h);
        let text = screen_text(&buf);
        assert!(text.contains("terminal"), "{w}x{h}: {text}");
        if w >= 20 && h >= 6 {
            assert!(text.contains("terminal too small"), "{w}x{h}: {text}");
            assert!(text.contains("need at least 60 x 20"), "{w}x{h}: {text}");
            assert!(
                text.contains(&format!("current {w} x {h}")),
                "{w}x{h}: {text}"
            );
        }
    }
    // Degenerate one-cell buffers must not panic either.
    let buf = render(&app, 1, 1);
    assert_eq!(buf.area.width, 1);
}

#[test]
fn every_screen_renders_at_the_minimum_size_and_larger_sizes() {
    let mut home = app(2);
    let small = render(&home, 60, 20);
    let text = screen_text(&small);
    assert!(!text.contains("terminal too small"), "{text}");
    for needle in ["key", "time", "words", "quote", "start", "live stats"] {
        assert!(text.contains(needle), "missing {needle:?}\n{text}");
    }

    // Help overlay.
    home.handle_key(key(KeyCode::Char('?')), Instant::now());
    let help = render(&home, 60, 20);
    let help_text = screen_text(&help);
    assert!(help_text.contains("help"), "{help_text}");
    assert!(help_text.contains("custom text"), "{help_text}");
    assert!(help_text.contains("stats screen"), "{help_text}");
    assert!(!help_text.contains("terminal too small"));
    home.handle_key(key(KeyCode::Esc), Instant::now());

    // Typing screen.
    let mut app = app(3);
    app.start_custom_test("alpha beta gamma").unwrap();
    for (w, h) in [(60, 20), (80, 24), (120, 40)] {
        let buf = render(&app, w, h);
        let text = screen_text(&buf);
        assert!(!text.contains("terminal too small"), "{w}x{h}: {text}");
        assert!(text.contains("custom"), "{w}x{h}: {text}");
        assert!(text.contains("alpha beta gamma"), "{w}x{h}: {text}");
    }

    // Results screen with a weak-key row.
    let app = finished_custom_app();
    for (w, h) in [(60, 20), (80, 24), (120, 40)] {
        let buf = render(&app, w, h);
        let text = screen_text(&buf);
        assert!(!text.contains("terminal too small"), "{w}x{h}: {text}");
        for needle in ["results", "weak keys", "a×1", "custom"] {
            assert!(text.contains(needle), "{w}x{h} missing {needle:?}\n{text}");
        }
    }

    // Stats screen reached from home after a recorded run.
    let mut app = finished_custom_app();
    let now = Instant::now();
    app.handle_key(key(KeyCode::Esc), now);
    app.handle_key(key(KeyCode::Char('a')), now);
    assert_eq!(app.screen, Screen::Stats);
    for (w, h) in [(60, 20), (80, 24), (120, 40)] {
        let buf = render(&app, w, h);
        let text = screen_text(&buf);
        assert!(!text.contains("terminal too small"), "{w}x{h}: {text}");
        for needle in ["stats", "1 run", "custom", "weak keys", "a×1", "recent"] {
            assert!(text.contains(needle), "{w}x{h} missing {needle:?}\n{text}");
        }
    }
}

#[test]
fn every_theme_renders_with_truecolor_and_256_color_fallback() {
    for theme in key::themes::THEMES {
        let mut app = app(4);
        app.config.theme = theme.id.to_owned();
        app.start_custom_test("hello world").unwrap();

        let truecolor = render(&app, 80, 24);
        assert!(!screen_text(&truecolor).contains("terminal too small"));

        app.colors_256 = true;
        for (w, h) in [(60, 20), (80, 24)] {
            let buf = render(&app, w, h);
            for y in 0..h {
                for x in 0..w {
                    let cell = &buf[(x, y)];
                    assert!(
                        !matches!(cell.fg, Color::Rgb(..)),
                        "truecolor fg for {} at {x},{y}",
                        theme.id
                    );
                    assert!(
                        !matches!(cell.bg, Color::Rgb(..)),
                        "truecolor bg for {} at {x},{y}",
                        theme.id
                    );
                }
            }
        }
    }
}

#[test]
fn notices_and_animation_toggle_do_not_break_the_minimum_layout() {
    let mut app = app(5);
    app.notice = Some("config: could not save /denied: permission denied".to_owned());
    let buf = render(&app, 60, 20);
    let bottom = row_text(&buf, 19);
    assert!(bottom.contains("could not save"), "{bottom}");

    app.config.animations = false;
    app.start_custom_test("one two").unwrap();
    let buf = render(&app, 60, 20);
    let text = screen_text(&buf);
    assert!(text.contains("one two"), "{text}");
    assert!(!text.contains("terminal too small"), "{text}");
}
