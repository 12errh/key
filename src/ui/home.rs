//! Home screen and help overlay.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::app::App;
use crate::config::Config;
use crate::content::{Mode, QuoteLength, TIME_OPTIONS, WORD_OPTIONS};

use super::{Painter, centered_top, draw_frame, draw_hints, fill_rect, span_width};

/// Inner content rows of the help card (the card itself is two rows taller).
const HELP_ROWS: u16 = 16;
const HELP_HEIGHT: u16 = HELP_ROWS + 2;

pub(crate) fn draw(p: &mut Painter, app: &App) {
    let footer_y = p.footer_top();
    // Simple, friendly controls.
    draw_hints(
        p,
        footer_y,
        &[
            ("enter", "start"),
            ("tab", "mode"),
            ("↑↓", "option"),
            ("?", "help"),
        ],
    );
    draw_hints(
        p,
        footer_y + 1,
        &[
            ("t", "theme"),
            ("p", "punct"),
            ("n", "numbers"),
            ("s", "live stats"),
            ("a", "stats"),
            ("esc", "quit"),
        ],
    );

    // Home block: tagline, gap, tabs, options, gap, toggles, gap, record.
    let block_h = 8;
    let top = centered_top(p.body_top(), p.body_bottom(), block_h);
    let theme = p.theme;

    p.put_centered(
        top,
        "practice deliberately, type beautifully",
        Style::new().fg(theme.sub),
    );
    draw_tabs(p, top + 2, app.config.mode);
    draw_options(p, top + 3, &app.config);
    draw_toggles(p, top + 5, app);
    draw_record(p, top + 7, app);
}

fn draw_tabs(p: &mut Painter, y: u16, active: Mode) {
    let theme = p.theme;
    let labels = [Mode::Time.label(), Mode::Words.label(), Mode::Quote.label()];
    let gap = 5u16;
    let labels_w: u16 = labels.iter().map(|label| span_width(label)).sum();
    let total = labels_w + gap * (labels.len() as u16 - 1);
    if total > p.w {
        return;
    }
    let mut x = p.x + (p.w - total) / 2;
    let right = p.right();
    for (i, mode) in Mode::ALL.into_iter().enumerate() {
        if i > 0 {
            x += gap;
        }
        let style = if mode == active {
            Style::new()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            Style::new().fg(theme.muted)
        };
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, labels[i], style);
    }
}

fn draw_options(p: &mut Painter, y: u16, config: &Config) {
    let theme = p.theme;
    let settings = config.settings();
    let (values, active): (Vec<String>, usize) = match config.mode {
        Mode::Time => (
            TIME_OPTIONS.iter().map(|v| v.to_string()).collect(),
            TIME_OPTIONS
                .iter()
                .position(|&v| v == settings.time_secs)
                .unwrap_or(0),
        ),
        Mode::Words => (
            WORD_OPTIONS.iter().map(|v| v.to_string()).collect(),
            WORD_OPTIONS
                .iter()
                .position(|&v| v == settings.word_count)
                .unwrap_or(0),
        ),
        Mode::Quote => (
            QuoteLength::ALL.iter().map(|q| q.id().to_owned()).collect(),
            QuoteLength::ALL
                .iter()
                .position(|&q| q == settings.quote_length)
                .unwrap_or(0),
        ),
        Mode::Custom => (Vec::new(), 0),
    };
    if values.is_empty() {
        return;
    }
    let gap = 1u16;
    let total: u16 =
        values.iter().map(|v| span_width(v) + 2).sum::<u16>() + gap * (values.len() as u16 - 1);
    if total > p.w {
        return;
    }
    let right = p.right();
    let mut x = p.x + (p.w - total) / 2;
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            x += gap;
        }
        let padded = format!(" {value} ");
        let style = if i == active {
            Style::new()
                .fg(theme.bg)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(theme.sub)
        };
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, &padded, style);
    }
}

fn draw_toggles(p: &mut Painter, y: u16, app: &App) {
    let theme = p.theme;
    let items = [
        ("punctuation", app.config.punctuation),
        ("numbers", app.config.numbers),
        ("live stats", app.config.live_stats),
    ];
    let sep = "  ·  ";
    let sep_w = span_width(sep);
    let items_w: u16 = items.iter().map(|(label, _)| 2 + span_width(label)).sum();
    let total = items_w + sep_w * (items.len() as u16 - 1);
    if total > p.w {
        return;
    }
    let right = p.right();
    let mut x = p.x + (p.w - total) / 2;
    for (i, (label, on)) in items.iter().enumerate() {
        if i > 0 {
            let max = right.saturating_sub(x);
            x = p.put(x, y, max, sep, Style::new().fg(theme.muted));
        }
        let (dot, dot_style, label_style) = if *on {
            (
                "●",
                Style::new().fg(theme.accent),
                Style::new().fg(theme.text),
            )
        } else {
            (
                "○",
                Style::new().fg(theme.muted),
                Style::new().fg(theme.muted),
            )
        };
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, dot, dot_style);
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, " ", label_style);
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, label, label_style);
    }
}

fn draw_record(p: &mut Painter, y: u16, app: &App) {
    let theme = p.theme;
    let descriptor = app.current_descriptor();
    let best = app.history.best(&descriptor);
    let count = app.history.count(&descriptor);
    let best_text = match best {
        Some(value) => format!("{value:.0} wpm"),
        None => "—".to_owned(),
    };
    let runs_text = match count {
        0 => "no runs yet".to_owned(),
        1 => "1 run".to_owned(),
        n => format!("{n} runs"),
    };
    let best_style = match best {
        Some(_) => Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        None => Style::new().fg(theme.muted),
    };
    let sep_style = Style::new().fg(theme.muted);
    let widths = [
        span_width("best"),
        2,
        span_width(&best_text),
        span_width("  ·  "),
        span_width(&runs_text),
    ];
    let total: u16 = widths.iter().sum();
    if total > p.w {
        return;
    }
    let right = p.right();
    let mut x = p.x + (p.w - total) / 2;
    let max = right.saturating_sub(x);
    x = p.put(x, y, max, "best", Style::new().fg(theme.muted));
    x += 2;
    let max = right.saturating_sub(x);
    x = p.put(x, y, max, &best_text, best_style);
    let max = right.saturating_sub(x);
    x = p.put(x, y, max, "  ·  ", sep_style);
    let max = right.saturating_sub(x);
    p.put(x, y, max, &runs_text, Style::new().fg(theme.sub));
}

// ---------------------------------------------------------------------------
// Help overlay
// ---------------------------------------------------------------------------

pub(crate) fn draw_help(p: &mut Painter) {
    let theme = p.theme;
    let card_w = p.w.min(66);
    let card_x = p.x + (p.w - card_w) / 2;
    let card_y = centered_top(p.area.y + 1, p.area.bottom(), HELP_HEIGHT);
    let rect = Rect::new(card_x, card_y, card_w, HELP_HEIGHT);
    fill_rect(p, rect, Style::new().bg(theme.panel));
    draw_frame(p, rect, Style::new().fg(theme.surface));

    let ix = card_x + 2;
    let iw = card_w - 4;
    let right = ix + iw;
    // The right-hand column needs 22 cells for its longest row
    // ("t p n s quick settings"); pull it in on narrow cards so it stays
    // inside the frame instead of painting over the border.
    let col2 = ix + iw.saturating_sub(22).min(32);
    let title_style = Style::new().fg(theme.text).add_modifier(Modifier::BOLD);
    let section_style = Style::new().fg(theme.accent).add_modifier(Modifier::BOLD);
    let key_style = Style::new().fg(theme.text);
    let desc_style = Style::new().fg(theme.sub);
    let note_style = Style::new().fg(theme.muted);
    let plain = PairStyles::new(key_style, desc_style, desc_style);
    let note_sep = PairStyles::new(key_style, desc_style, note_style);

    let row = |r: u16| card_y + 1 + r;

    // Header.
    let _ = p.put(ix, row(0), iw, "help", title_style);
    let close = "esc or ?  close";
    let close_w = span_width(close);
    if close_w <= iw {
        let _ = p.put(ix + iw - close_w, row(0), close_w, close, note_style);
    }

    // Section: home.
    let _ = p.put(ix, row(2), iw, "home", section_style);
    draw_pair(p, ix + 2, row(3), right, &[("enter", "start test")], plain);
    draw_pair(
        p,
        col2,
        row(3),
        right,
        &[("tab / ←→", "switch mode")],
        plain,
    );
    draw_pair(p, ix + 2, row(4), right, &[("↑↓", "change option")], plain);
    draw_pair(p, col2, row(4), right, &[("a", "stats screen")], plain);
    draw_pair(
        p,
        ix + 2,
        row(5),
        right,
        &[("t p n s", "quick settings")],
        plain,
    );
    draw_pair(p, col2, row(5), right, &[("paste", "custom text")], plain);

    // Section: typing.
    let _ = p.put(ix, row(6), iw, "typing", section_style);
    draw_pair(
        p,
        ix + 2,
        row(7),
        right,
        &[("type", "just start typing")],
        plain,
    );
    draw_pair(p, col2, row(7), right, &[("tab", "new test")], plain);
    draw_pair(
        p,
        ix + 2,
        row(8),
        right,
        &[("backspace", "fix a typo")],
        plain,
    );
    draw_pair(p, col2, row(8), right, &[("esc", "back home")], plain);

    // Section: global shortcuts.
    let _ = p.put(ix, row(10), iw, "anywhere", section_style);
    let mut x = ix + 2;
    for (key, desc) in [
        ("^t", "theme"),
        ("^p", "punct"),
        ("^n", "numbers"),
        ("^l", "live stats"),
    ] {
        x = draw_pair_x(p, x, row(11), right, &[(key, desc)], note_sep) + 2;
    }
    let end = draw_pair_x(p, ix + 2, row(12), right, &[("^c", "quit")], note_sep);
    let _ = p.put(
        end + 2,
        row(12),
        (ix + iw).saturating_sub(end + 2),
        "global shortcuts work on every screen",
        note_style,
    );

    // Plain-language metric notes.
    let _ = p.put(
        ix + 2,
        row(14),
        iw - 2,
        "net wpm counts correct keys; raw counts all keys,",
        note_style,
    );
    let _ = p.put(
        ix + 2,
        row(15),
        iw - 2,
        "spaces count; corrections never erase mistakes.",
        note_style,
    );
}

#[derive(Clone, Copy)]
struct PairStyles {
    key: Style,
    sep: Style,
    desc: Style,
}

impl PairStyles {
    fn new(key: Style, desc: Style, sep: Style) -> Self {
        Self { key, sep, desc }
    }
}

/// Draw key/description pairs starting at `x`. Returns the column after the
/// last pair. Pairs are separated by two spaces and clipped before `right`.
/// Used for compact shortcut rows inside the help card.
fn draw_pair(
    p: &mut Painter,
    x: u16,
    y: u16,
    right: u16,
    pairs: &[(&str, &str)],
    styles: PairStyles,
) {
    let _ = draw_pair_x(p, x, y, right, pairs, styles);
}

fn draw_pair_x(
    p: &mut Painter,
    mut x: u16,
    y: u16,
    right: u16,
    pairs: &[(&str, &str)],
    styles: PairStyles,
) -> u16 {
    let right = right.min(p.right());
    for (i, (key, desc)) in pairs.iter().enumerate() {
        if i > 0 {
            let max = right.saturating_sub(x);
            x = p.put(x, y, max, "  ", styles.sep);
        }
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, key, styles.key);
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, " ", styles.sep);
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, desc, styles.desc);
    }
    x
}

#[cfg(test)]
mod tests {
    use super::super::tests::{render, row_text, test_app};
    use crate::content::Mode;
    use crate::history::Record;

    fn screen_text(buf: &ratatui::buffer::Buffer) -> String {
        (0..buf.area.height)
            .map(|y| row_text(buf, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn home_shows_modes_options_toggles_and_shortcuts() {
        let app = test_app(11);
        let buf = render(&app, 64, 20);
        let text = screen_text(&buf);
        for needle in [
            "key",
            "Catppuccin Mocha",
            "time",
            "words",
            "quote",
            "30",
            "punctuation",
            "numbers",
            "live stats",
            "best",
            "no runs yet",
            "mode",
            "start",
            "help",
        ] {
            assert!(text.contains(needle), "missing {needle:?} in\n{text}");
        }
        assert!(!text.contains("terminal too small"));
    }

    #[test]
    fn home_highlighting_follows_the_config() {
        let mut app = test_app(12);
        app.config.mode = Mode::Words;
        app.config.word_count = 50;
        app.config.punctuation = true;
        app.config.live_stats = false;
        let buf = render(&app, 72, 24);
        let text = screen_text(&buf);
        assert!(text.contains("50"));
        // The active pill has the accent background.
        let theme = app.config.theme();
        let found = (0..buf.area.height).any(|y| {
            (0..buf.area.width)
                .any(|x| buf[(x, y)].bg == theme.accent && buf[(x, y)].symbol() == "5")
        });
        assert!(found, "active option pill not highlighted");
        // Active toggle shows the filled dot.
        assert!(text.contains("● punctuation"));
        assert!(text.contains("○ live stats"));
    }

    #[test]
    fn home_record_reflects_history_for_the_selected_mode() {
        let mut app = test_app(13);
        let make = |descriptor: &str, wpm: f64| Record {
            timestamp: 1,
            descriptor: descriptor.to_owned(),
            wpm,
            raw: wpm,
            accuracy: 100.0,
            consistency: 100.0,
            duration_secs: 30.0,
            chars_correct: 100,
            chars_incorrect: 0,
            chars_extra: 0,
            chars_missed: 0,
            weak_keys: vec![],
        };
        app.history.push(make("time 30", 71.4));
        app.history.push(make("time 30", 83.6));
        app.history.push(make("time 60", 99.0));
        let buf = render(&app, 64, 20);
        let text = screen_text(&buf);
        assert!(text.contains("84 wpm"), "{text}");
        assert!(text.contains("2 runs"), "{text}");
        assert!(!text.contains("99 wpm"));

        app.config.time_secs = 60;
        let buf = render(&app, 64, 20);
        let text = screen_text(&buf);
        assert!(text.contains("99 wpm"), "{text}");
        assert!(text.contains("1 run"), "{text}");
    }

    #[test]
    fn help_card_replaces_the_home_body_and_fits_the_minimum_terminal() {
        let mut app = test_app(14);
        app.show_help = true;
        for (w, h) in [(60, 20), (64, 20), (80, 24), (120, 40)] {
            let buf = render(&app, w, h);
            let text = screen_text(&buf);
            assert!(text.contains("help"), "{w}x{h}\n{text}");
            assert!(text.contains("esc or ?  close"), "{w}x{h}\n{text}");
            assert!(text.contains("switch mode"), "{w}x{h}\n{text}");
            assert!(text.contains("quick settings"), "{w}x{h}\n{text}");
            assert!(text.contains("t p n s quick settings"), "{w}x{h}\n{text}");
            assert!(text.contains("backspace"), "{w}x{h}\n{text}");
            assert!(text.contains("every screen"), "{w}x{h}\n{text}");
            assert!(
                text.contains("corrections never erase mistakes"),
                "{w}x{h}\n{text}"
            );
            // The home body is hidden while help is open.
            assert!(!text.contains("practice deliberately"), "{w}x{h}\n{text}");
            // The footer is not painted behind the card.
            assert!(!text.contains("no runs yet"), "{w}x{h}\n{text}");
        }
    }

    #[test]
    fn help_card_stays_inside_the_screen_at_minimum_size() {
        let mut app = test_app(15);
        app.show_help = true;
        let theme = app.config.theme();
        let buf = render(&app, 60, 20);
        // At 60 columns the content column starts at x = 2 and spans 56 cells,
        // so the card's top-left corner sits at (2, 1).
        assert_eq!(buf[(2, 1)].symbol(), "╭");
        assert_eq!(buf[(2, 18)].symbol(), "╰");
        // Card uses the panel background, borders included.
        assert_eq!(buf[(10, 1)].bg, theme.panel);
        // Card content stays inside the padding columns, leaving the frame
        // intact on every row (including the "quick settings" row).
        for y in 2..18 {
            let right = buf[(57, y)].symbol();
            assert_eq!(right, "│", "right border damaged on row {y}");
            let padding = buf[(56, y)].symbol();
            assert!(
                padding == " " || padding.is_empty(),
                "content spilled into right padding on row {y}: {padding:?}"
            );
        }
        // Rows above/below the card keep the plain theme background.
        assert_eq!(buf[(10, 0)].bg, theme.bg);
        assert_eq!(buf[(10, 19)].bg, theme.bg);
    }

    #[test]
    fn home_does_not_overflow_on_large_terminals() {
        let app = test_app(16);
        let buf = render(&app, 140, 50);
        let text = screen_text(&buf);
        assert!(text.contains("practice deliberately, type beautifully"));
        // Content column is capped at 72 cells: the outer margins stay blank.
        for y in 1..50 {
            for x in 0..34 {
                let symbol = buf[(x, y)].symbol();
                assert!(
                    symbol == " " || symbol.is_empty(),
                    "stray glyph at {x},{y}: {symbol:?}"
                );
            }
        }
    }
}
