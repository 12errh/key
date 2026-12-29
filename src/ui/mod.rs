//! Direct-to-buffer rendering.
//!
//! Every screen is painted cell by cell into the Ratatui buffer. Layout is
//! recomputed for the current terminal size on each frame, so resizing is
//! instant and nothing is retained between frames.

use std::time::Instant;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;

use crate::app::{App, Screen};
use crate::themes::Theme;

mod home;
mod results;
mod stats;
mod typing;

pub const MIN_WIDTH: u16 = 60;
pub const MIN_HEIGHT: u16 = 20;
/// Widest the centered content column ever gets.
pub const CONTENT_MAX: u16 = 72;
/// Blank columns kept on each side of the content column.
const SIDE_MARGIN: u16 = 2;

/// Width of a string in terminal cells. All glyphs used by the interface are
/// single-width, but measuring through Ratatui keeps us honest.
pub(crate) fn span_width(text: &str) -> u16 {
    Span::raw(text).width() as u16
}

/// Shared state for one frame of painting.
pub(crate) struct Painter<'a> {
    pub buf: &'a mut Buffer,
    pub area: Rect,
    /// Left edge of the centered content column.
    pub x: u16,
    /// Width of the centered content column.
    pub w: u16,
    pub theme: Theme,
    pub now: Instant,
}

impl<'a> Painter<'a> {
    pub fn right(&self) -> u16 {
        self.x + self.w
    }

    /// Top row of the body region (below the top bar and its breathing row).
    pub fn body_top(&self) -> u16 {
        self.area.y + 2
    }

    /// Exclusive bottom row of the body region. The two footer rows live at
    /// `footer_top()` and `footer_top() + 1`; the very last row stays blank.
    pub fn footer_top(&self) -> u16 {
        self.area.bottom().saturating_sub(3)
    }

    pub fn body_bottom(&self) -> u16 {
        self.footer_top()
    }

    /// Draw text clipped to the terminal, starting at `(x, y)`. Returns the
    /// column after the last glyph written.
    pub fn put(&mut self, x: u16, y: u16, max_w: u16, text: &str, style: Style) -> u16 {
        let area = self.area;
        if text.is_empty()
            || max_w == 0
            || y < area.y
            || y >= area.bottom()
            || x < area.x
            || x >= area.right()
        {
            return x;
        }
        let limit = max_w.min(area.right() - x) as usize;
        self.buf.set_stringn(x, y, text, limit, style).0
    }

    /// Draw at the left edge of the content column.
    pub fn put_left(&mut self, y: u16, text: &str, style: Style) -> u16 {
        let (x, w) = (self.x, self.w);
        self.put(x, y, w, text, style)
    }

    /// Draw horizontally centered inside the content column.
    pub fn put_centered(&mut self, y: u16, text: &str, style: Style) -> u16 {
        let tw = span_width(text).min(self.w);
        let x = self.x + (self.w - tw) / 2;
        let w = self.w - (x - self.x);
        self.put(x, y, w, text, style)
    }

    /// Draw right-aligned against the right edge of the content column.
    pub fn put_right(&mut self, y: u16, text: &str, style: Style) -> u16 {
        let tw = span_width(text).min(self.w);
        let x = self.right() - tw;
        let w = self.w - (x - self.x);
        self.put(x, y, w, text, style)
    }
}

/// Top of a block of `height` rows centered in the half-open row range
/// `[top, bottom)`.
pub(crate) fn centered_top(top: u16, bottom: u16, height: u16) -> u16 {
    top + bottom.saturating_sub(top).saturating_sub(height) / 2
}

/// Paint the entire frame for `app` at instant `now`.
pub fn draw(buf: &mut Buffer, app: &App, now: Instant) {
    let area = buf.area;
    let theme = app.config.theme().adapted(app.colors_256);

    // Start from a clean slate every frame, then wash the whole terminal in
    // the theme background so no default-background patches ever show.
    buf.reset();
    buf.set_style(area, Style::new().bg(theme.bg).fg(theme.text));

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        draw_too_small(buf, area, &theme);
        return;
    }

    let w = area.width.saturating_sub(SIDE_MARGIN * 2).min(CONTENT_MAX);
    let x = area.x + (area.width - w) / 2;
    let mut p = Painter {
        buf,
        area,
        x,
        w,
        theme,
        now,
    };

    draw_topbar(&mut p, app);

    if app.screen == Screen::Home && app.show_help {
        home::draw_help(&mut p);
        return;
    }

    match app.screen {
        Screen::Home => home::draw(&mut p, app),
        Screen::Typing => typing::draw(&mut p, app),
        Screen::Results => results::draw(&mut p, app),
        Screen::Stats => stats::draw(&mut p, app),
    }

    if let Some(notice) = &app.notice {
        let y = p.area.bottom().saturating_sub(1);
        let style = Style::new().fg(theme.error).add_modifier(Modifier::BOLD);
        p.put_centered(y, notice, style);
    }
}

fn draw_topbar(p: &mut Painter, app: &App) {
    let theme = p.theme;
    // Cute brand mark with a tiny blink animation (disabled with animations).
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let blink = app.config.animations && (millis / 300).is_multiple_of(18);
    let face = if blink { "( -.-) " } else { "( ^.^) " };
    let brand = Style::new().fg(theme.accent).add_modifier(Modifier::BOLD);
    let name = Style::new().fg(theme.text).add_modifier(Modifier::BOLD);
    let x = p.x;
    let y = p.area.y;
    let mut cursor = p.put(x, y, p.w, face, brand);
    let remaining = p.right().saturating_sub(cursor);
    cursor = p.put(cursor, y, remaining, "key", name);

    // Right side: current theme and the shortcut that cycles it. Plain `t`
    // only works on the home screen; elsewhere it is Ctrl+T.
    let label_w = span_width(theme.label);
    let theme_hint = if app.screen == Screen::Home && !app.show_help {
        "  t theme"
    } else {
        "  ^t theme"
    };
    let lockup_w = label_w + span_width(theme_hint);
    let left_used = cursor.saturating_sub(x);
    if p.w >= left_used + 2 + lockup_w {
        let rx = p.right() - lockup_w;
        let label_style = Style::new().fg(theme.sub);
        let hint_style = Style::new().fg(theme.muted);
        let end = p.put(rx, y, label_w, theme.label, label_style);
        p.put(end, y, p.right() - end, theme_hint, hint_style);
    }
}

fn draw_too_small(buf: &mut Buffer, area: Rect, theme: &Theme) {
    let title_style = Style::new().fg(theme.accent).add_modifier(Modifier::BOLD);
    let body_style = Style::new().fg(theme.muted);
    let title = "terminal too small";
    let need = format!("need at least {MIN_WIDTH} x {MIN_HEIGHT}");
    let have = format!("current {} x {}", area.width, area.height);
    let top = area.y + area.height.saturating_sub(3) / 2;
    for (i, (text, style)) in [
        (title, title_style),
        (need.as_str(), body_style),
        (have.as_str(), body_style),
    ]
    .into_iter()
    .enumerate()
    {
        let y = top + i as u16;
        if y >= area.bottom() {
            break;
        }
        let tw = span_width(text).min(area.width);
        let x = area.x + (area.width - tw) / 2;
        buf.set_stringn(x, y, text, area.right().saturating_sub(x) as usize, style);
    }
}

/// A small centered hint explaining which key does what. Key names use the
/// main text colour, descriptions the quieter muted tone. The gap between
/// items adapts to the available width so the footer never wraps or clips.
pub(crate) fn draw_hints(p: &mut Painter, y: u16, items: &[(&str, &str)]) {
    if items.is_empty() {
        return;
    }
    let key_style = Style::new().fg(p.theme.sub).add_modifier(Modifier::BOLD);
    let desc_style = Style::new().fg(p.theme.muted);
    let (x0, w) = (p.x, p.w);
    let items_w: u16 = items
        .iter()
        .map(|(key, desc)| span_width(key) + 1 + span_width(desc))
        .sum();
    let mut chosen_gap = 0u16;
    for gap in [3u16, 2, 1, 0] {
        let total = items_w + gap * (items.len() as u16 - 1);
        if total <= w {
            chosen_gap = gap;
            break;
        }
    }
    let total = items_w + chosen_gap * (items.len() as u16 - 1);
    if total > w {
        // Extremely narrow terminal: there is no graceful layout, so draw the
        // first item only and let the rest clip rather than overlapping.
        let (key, desc) = items[0];
        let _ = p.put(x0, y, w, key, key_style);
        let desc_x = x0 + (span_width(key) + 1).min(w);
        let _ = p.put(
            desc_x,
            y,
            p.right().saturating_sub(desc_x),
            desc,
            desc_style,
        );
        return;
    }
    let mut x = x0 + (w - total) / 2;
    for (i, (key, desc)) in items.iter().enumerate() {
        if i > 0 {
            x += chosen_gap;
        }
        let max = p.right().saturating_sub(x);
        let next = p.put(x, y, max, key, key_style);
        x = p.put(next, y, p.right().saturating_sub(next), " ", desc_style);
        let next = p.put(x, y, p.right().saturating_sub(x), desc, desc_style);
        x = next;
    }
}

/// A centered plain note line (used for the second footer row).
pub(crate) fn draw_note(p: &mut Painter, y: u16, text: &str) {
    let style = Style::new().fg(p.theme.muted);
    p.put_centered(y, text, style);
}

/// Fill a rectangle (already inside the terminal) with a style.
pub(crate) fn fill_rect(p: &mut Painter, rect: Rect, style: Style) {
    p.buf.set_style(rect, style);
}

/// Draw a rounded frame around `rect` using single-cell glyphs. Any colour
/// the style leaves unset stays as it was on the cell (so a frame drawn over
/// a panel keeps the panel background).
pub(crate) fn draw_frame(p: &mut Painter, rect: Rect, style: Style) {
    if rect.width < 2 || rect.height < 2 {
        return;
    }
    let right = rect.right() - 1;
    let bottom = rect.bottom() - 1;
    let put = |buf: &mut Buffer, x: u16, y: u16, glyph: &str| {
        buf[(x, y)].set_symbol(glyph).set_style(style);
    };
    put(p.buf, rect.x, rect.y, "╭");
    put(p.buf, right, rect.y, "╮");
    put(p.buf, rect.x, bottom, "╰");
    put(p.buf, right, bottom, "╯");
    for x in (rect.x + 1)..right {
        put(p.buf, x, rect.y, "─");
        put(p.buf, x, bottom, "─");
    }
    for y in (rect.y + 1)..bottom {
        put(p.buf, rect.x, y, "│");
        put(p.buf, right, y, "│");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::config::{Config, Paths};
    use crate::content::Rng;
    use crate::history::History;
    use std::path::Path;

    pub(crate) fn test_app(seed: u64) -> App {
        App::new(
            Config::default(),
            History::default(),
            Paths::in_dir(Path::new("/nonexistent-key-ui-test")),
            false,
            Rng::from_seed(seed),
        )
    }

    pub(crate) fn render(app: &App, w: u16, h: u16) -> Buffer {
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        draw(&mut buf, app, Instant::now());
        buf
    }

    /// Collect the symbols of one row as a string (empty cells become spaces).
    pub(crate) fn row_text(buf: &Buffer, y: u16) -> String {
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

    fn all_rows(buf: &Buffer) -> String {
        (0..buf.area.height)
            .map(|y| row_text(buf, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn tiny_terminals_show_a_helpful_warning() {
        let app = test_app(1);
        for (w, h) in [(59, 20), (60, 19), (40, 10)] {
            let buf = render(&app, w, h);
            let text = all_rows(&buf);
            assert!(text.contains("terminal too small"), "{w}x{h}: {text}");
            assert!(text.contains("60 x 20"), "{w}x{h}: {text}");
            assert!(text.contains(&format!("{w} x {h}")), "{w}x{h}: {text}");
        }
        // Very narrow terminals clip the message but still name the problem.
        let buf = render(&app, 10, 5);
        assert!(all_rows(&buf).contains("terminal"));
    }

    #[test]
    fn minimum_size_renders_every_screen_without_panicking() {
        let mut app = test_app(2);
        // Home.
        let buf = render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert!(!all_rows(&buf).contains("terminal too small"));
        assert!(all_rows(&buf).contains("key"));

        // Typing.
        app.config.mode = crate::content::Mode::Words;
        app.start_test();
        let buf = render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert!(!all_rows(&buf).contains("terminal too small"));

        // Results: finish a ten word test deterministically.
        let words = app.test.as_ref().unwrap().words.clone();
        let now = app.test.as_ref().map(|_| Instant::now()).unwrap();
        for (i, word) in words.iter().enumerate() {
            for ch in word.chars() {
                let event = ratatui::crossterm::event::KeyEvent::new(
                    ratatui::crossterm::event::KeyCode::Char(ch),
                    ratatui::crossterm::event::KeyModifiers::NONE,
                );
                app.handle_key(event, now);
            }
            if i + 1 < words.len() {
                let event = ratatui::crossterm::event::KeyEvent::new(
                    ratatui::crossterm::event::KeyCode::Char(' '),
                    ratatui::crossterm::event::KeyModifiers::NONE,
                );
                app.handle_key(event, now);
            }
        }
        assert_eq!(app.screen, Screen::Results);
        let buf = render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert!(!all_rows(&buf).contains("terminal too small"));
    }

    #[test]
    fn every_theme_draws_on_home_and_typing() {
        use crate::themes::THEMES;
        for theme in THEMES {
            let mut app = test_app(5);
            app.config.theme = theme.id.to_owned();
            let buf = render(&app, 80, 24);
            assert_eq!(buf[(0, 0)].bg, theme.bg, "{}", theme.id);
            assert_eq!(buf[(79, 23)].bg, theme.bg, "{}", theme.id);
            let text = all_rows(&buf);
            assert!(text.contains(theme.label), "{}", theme.id);

            app.start_test();
            let buf = render(&app, 80, 24);
            assert_eq!(buf[(0, 0)].bg, theme.bg, "{}", theme.id);
        }
    }

    #[test]
    fn theme_background_covers_every_cell() {
        let mut app = test_app(6);
        app.start_test();
        let theme = app.config.theme();
        let buf = render(&app, 70, 22);
        let mut caret_cells = 0;
        for y in 0..22 {
            for x in 0..70 {
                let cell = &buf[(x, y)];
                assert_eq!(cell.bg, theme.bg, "cell {x},{y}");
                if cell.modifier.contains(Modifier::UNDERLINED)
                    && cell.modifier.contains(Modifier::BOLD)
                {
                    // caret cells use accent-ish fg (liquid pulse), not muted/sub.
                    caret_cells += 1;
                }
            }
        }
        // Before typing begins the sleek caret appears in focus + word rows.
        assert!(
            (1..=2).contains(&caret_cells),
            "expected typing caret cells, got {caret_cells}"
        );
    }

    #[test]
    fn narrow_hint_fallback_is_clipped_to_the_content_column() {
        let theme = &crate::themes::THEMES[0];
        let mut buf = Buffer::empty(Rect::new(0, 0, 60, 5));
        let mut p = Painter {
            buf: &mut buf,
            area: Rect::new(0, 0, 60, 5),
            x: 2,
            w: 20,
            theme: *theme,
            now: Instant::now(),
        };
        draw_hints(&mut p, 0, &[("abcdef", "0123456789abcdefghij"), ("x", "y")]);
        let row = row_text(&buf, 0);
        assert!(row.contains("abcdef"), "{row}");
        // Nothing may spill into the side margin past the content column.
        for x in 22..60 {
            let symbol = buf[(x, 0)].symbol();
            assert!(
                symbol == " " || symbol.is_empty(),
                "stray glyph at {x}: {symbol:?}\n{row}"
            );
        }
    }

    #[test]
    fn fallback_palette_replaces_every_truecolor_cell() {
        let mut app = test_app(8);
        app.colors_256 = true;
        app.start_test();
        let theme = app.config.theme().adapted(true);
        let buf = render(&app, 72, 24);
        assert_eq!(buf[(0, 0)].bg, theme.bg);
        for y in 0..24 {
            for x in 0..72 {
                let cell = &buf[(x, y)];
                assert!(
                    !matches!(cell.fg, ratatui::style::Color::Rgb(..)),
                    "truecolor fg leaked at {x},{y}: {:?}",
                    cell.fg
                );
                assert!(
                    !matches!(cell.bg, ratatui::style::Color::Rgb(..)),
                    "truecolor bg leaked at {x},{y}: {:?}",
                    cell.bg
                );
            }
        }
    }

    #[test]
    fn notices_are_rendered_on_the_bottom_row() {
        let mut app = test_app(9);
        app.notice = Some("config: could not save /denied: permission denied".to_owned());
        let buf = render(&app, 80, 24);
        let bottom = row_text(&buf, 23);
        assert!(bottom.contains("could not save"), "{bottom}");
    }

    #[test]
    fn redrawing_into_the_same_buffer_is_clean() {
        // A stale buffer with junk in it must not leak into the frame.
        let mut app = test_app(7);
        let mut buf = Buffer::empty(Rect::new(0, 0, 70, 22));
        for cell in buf.content.iter_mut() {
            cell.set_symbol("X");
        }
        draw(&mut buf, &app, Instant::now());
        let home = all_rows(&buf);
        assert!(!home.contains('X'), "{home}");
        app.start_test();
        draw(&mut buf, &app, Instant::now());
        let typing = all_rows(&buf);
        assert!(!typing.contains('X'), "{typing}");
    }
}
