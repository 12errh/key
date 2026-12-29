//! Typing screen: wrapped word viewport, caret and live statistics.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::style::{Modifier, Style};

use crate::app::App;
use crate::content::Mode;
use crate::engine::TypingTest;

use super::{Painter, centered_top, draw_hints, draw_note, span_width};

const VISIBLE_LINES: usize = 3;

pub(crate) fn draw(p: &mut Painter, app: &App) {
    let Some(test) = &app.test else {
        return;
    };
    let theme = p.theme;

    let footer_y = p.footer_top();
    draw_hints(
        p,
        footer_y,
        &[
            ("esc", "home"),
            ("tab", "new test"),
            ("^w", "clear word"),
            ("^T", "theme"),
            ("^C", "quit"),
        ],
    );
    draw_note(
        p,
        footer_y + 1,
        "backspace fixes typos — every keystroke still counts",
    );

    // Block: meta, live line, gap, three word rows, attribution row.
    let block_h = 7;
    let start = centered_top(p.body_top(), p.body_bottom(), block_h);
    draw_meta(p, app, test, start);
    draw_live(p, app, test, start + 1);
    draw_words(p, app, test, start + 3);
    if let Some(quote) = test.quote() {
        let attribution = format!("— {}", quote.author);
        p.put_right(start + 6, &attribution, Style::new().fg(theme.muted));
    }
}

fn draw_meta(p: &mut Painter, app: &App, test: &TypingTest, y: u16) {
    let theme = p.theme;
    let settings = &test.settings;
    let timer = app.timer_label(p.now);
    let timer_w = span_width(&timer);
    let right = p.right();
    // Keep two columns between the descriptor and the right-aligned timer.
    let reserve = timer_w.saturating_add(2);

    let mut x = p.x;
    let max = right.saturating_sub(x).saturating_sub(reserve);
    x = p.put(
        x,
        y,
        max,
        settings.mode.label(),
        Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
    );

    let option_text = match settings.mode {
        Mode::Time => format!(" {}", settings.time_secs),
        Mode::Words => format!(" {}", settings.word_count),
        Mode::Quote => format!(" {}", settings.quote_length.id()),
        Mode::Custom => " custom".to_owned(),
    };
    let max = right.saturating_sub(x).saturating_sub(reserve);
    x = p.put(
        x,
        y,
        max,
        &option_text,
        Style::new().fg(theme.text).add_modifier(Modifier::BOLD),
    );

    // Punctuation and numbers only decorate generated tests; quote text is
    // fixed, so do not advertise those modifiers while typing a quote.
    for (enabled, label) in [
        (settings.punctuation, "punctuation"),
        (settings.numbers, "numbers"),
    ] {
        if !enabled || matches!(settings.mode, Mode::Quote | Mode::Custom) {
            continue;
        }
        let max = right.saturating_sub(x).saturating_sub(reserve);
        x = p.put(x, y, max, "  ·  ", Style::new().fg(theme.muted));
        let max = right.saturating_sub(x).saturating_sub(reserve);
        x = p.put(x, y, max, label, Style::new().fg(theme.muted));
    }

    // Countdown turns red in the last five seconds of a timed test.
    let timer_color = if settings.mode == Mode::Time {
        match test.remaining(p.now) {
            Some(remaining) if test.started() && remaining <= Duration::from_secs(5) => theme.error,
            _ => theme.accent,
        }
    } else {
        theme.text
    };
    let timer_style = Style::new().fg(timer_color).add_modifier(Modifier::BOLD);
    let tx = right - timer_w.min(p.w);
    p.put(tx, y, right.saturating_sub(tx), &timer, timer_style);
}

fn draw_live(p: &mut Painter, app: &App, test: &TypingTest, y: u16) {
    let theme = p.theme;
    if !test.started() {
        p.put_left(y, "start typing to begin", Style::new().fg(theme.muted));
        return;
    }
    if !app.config.live_stats {
        return;
    }
    let wpm = format!("{:.0}", test.live_wpm(p.now));
    let accuracy = format!("{:.0}%", test.live_accuracy());
    let value_style = Style::new().fg(theme.text).add_modifier(Modifier::BOLD);
    let label_style = Style::new().fg(theme.muted);
    let right = p.right();
    let mut x = p.x;
    let max = right.saturating_sub(x);
    x = p.put(x, y, max, &wpm, value_style);
    let max = right.saturating_sub(x);
    x = p.put(x, y, max, " wpm", label_style);
    x += 4;
    let max = right.saturating_sub(x);
    x = p.put(x, y, max, &accuracy, value_style);
    let max = right.saturating_sub(x);
    p.put(x, y, max, " acc", label_style);
}

fn liquid_caret_style(theme: &crate::themes::Theme, animated: bool) -> Style {
    if !animated {
        return Style::new()
            .fg(theme.accent)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    }
    // Smooth liquid pulse by blending accent toward text color.
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let phase = (ms % 1000) as f32 / 1000.0;
    let wave = if phase < 0.5 {
        phase * 2.0
    } else {
        (1.0 - phase) * 2.0
    };
    let color = blend(theme.accent, theme.text, 0.05 + wave * 0.45);
    Style::new()
        .fg(color)
        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
}

fn blend(a: ratatui::style::Color, b: ratatui::style::Color, t: f32) -> ratatui::style::Color {
    use ratatui::style::Color::Rgb;
    match (a, b) {
        (Rgb(ar, ag, ab), Rgb(br, bg, bb)) => {
            let lerp = |x: u8, y: u8| -> u8 {
                (x as f32 + (y as f32 - x as f32) * t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            Rgb(lerp(ar, br), lerp(ag, bg), lerp(ab, bb))
        }
        _ => a,
    }
}

// ---------------------------------------------------------------------------
// Word wrapping
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WordPos {
    pub word: usize,
    pub col: u16,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct WrapLayout {
    pub lines: Vec<Vec<WordPos>>,
    pub word_line: Vec<usize>,
}

/// Greedy word wrap. `lengths[i]` is the visual width reserved for word `i`:
/// normally its target length, or the typed length when the typist has gone
/// past the end of the word (extra characters must not collide with the next
/// word). Words are separated by one column.
pub(crate) fn wrap_lengths(lengths: &[usize], width: u16) -> WrapLayout {
    let width = width.max(1);
    let mut lines: Vec<Vec<WordPos>> = Vec::new();
    let mut word_line = vec![0usize; lengths.len()];
    let mut current: Vec<WordPos> = Vec::new();
    let mut line_idx = 0usize;
    let mut cursor: u16 = 0;

    for (i, &len) in lengths.iter().enumerate() {
        let len = len.min(u16::MAX as usize) as u16;
        let needs_space = !current.is_empty();
        let candidate = cursor
            .saturating_add(if needs_space { 1 } else { 0 })
            .saturating_add(len);
        if needs_space && candidate > width {
            lines.push(std::mem::take(&mut current));
            line_idx += 1;
            cursor = 0;
        }
        let col = if current.is_empty() { 0 } else { cursor + 1 };
        current.push(WordPos { word: i, col });
        word_line[i] = line_idx;
        cursor = col.saturating_add(len);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    WrapLayout { lines, word_line }
}

// ---------------------------------------------------------------------------
// Word rendering
// ---------------------------------------------------------------------------

fn draw_words(p: &mut Painter, app: &App, test: &TypingTest, y0: u16) {
    // Reserve enough columns for the current input, including extra letters
    // typed past the end of a word, so nothing overlaps its neighbours.
    let lengths: Vec<usize> = (0..test.words.len())
        .map(|i| test.words[i].len().max(test.typed[i].len()))
        .collect();
    let width = p.w;
    let layout = wrap_lengths(&lengths, width);

    let current_line = layout.word_line.get(test.current).copied().unwrap_or(0);
    let total = layout.lines.len();
    let start_line = if total <= VISIBLE_LINES {
        0
    } else {
        current_line.saturating_sub(1).min(total - VISIBLE_LINES)
    };

    for row in 0..VISIBLE_LINES {
        let Some(line) = layout.lines.get(start_line + row) else {
            break;
        };
        let y = y0 + row as u16;
        if y >= p.area.bottom() {
            break;
        }
        let is_current_line = start_line + row == current_line;
        for pos in line {
            let base_x = p.x + pos.col;
            draw_word(
                p,
                test,
                pos.word,
                base_x,
                y,
                is_current_line,
                app.config.animations,
            );
        }
    }
}

fn draw_word(
    p: &mut Painter,
    test: &TypingTest,
    word_idx: usize,
    base_x: u16,
    y: u16,
    is_current_line: bool,
    animations: bool,
) {
    let theme = p.theme;
    let target = &test.words[word_idx];
    let typed = &test.typed[word_idx];
    let right = p.right();
    let target_bytes = target.as_bytes();
    let typed_bytes = typed.as_bytes();

    if word_idx < test.current {
        // Committed word: correct letters in text colour, wrong letters in
        // the error colour, characters skipped by an early space dimmed.
        for (pos, &ch) in target_bytes.iter().enumerate() {
            let x = base_x + pos as u16;
            if x >= right {
                break;
            }
            let style = match typed_bytes.get(pos) {
                Some(&actual) if actual == ch => Style::new().fg(theme.text),
                Some(_) => Style::new().fg(theme.error),
                None => Style::new().fg(theme.error).add_modifier(Modifier::DIM),
            };
            set_cell(p.buf, x, y, ch as char, style);
        }
        let extra_style = Style::new()
            .fg(theme.error)
            .add_modifier(Modifier::UNDERLINED);
        for (pos, &ch) in typed_bytes.iter().enumerate().skip(target_bytes.len()) {
            let x = base_x + pos as u16;
            if x >= right {
                break;
            }
            set_cell(p.buf, x, y, ch as char, extra_style);
        }
        return;
    }

    if word_idx == test.current {
        let typed_len = typed_bytes.len();
        // Sleek liquid caret: underline with a smooth pulse.
        let caret_style = liquid_caret_style(&theme, animations);

        for (pos, &ch) in target_bytes.iter().enumerate() {
            let x = base_x + pos as u16;
            if x >= right {
                break;
            }
            let style = if pos < typed_len {
                if typed_bytes[pos] == ch {
                    Style::new().fg(theme.text)
                } else {
                    Style::new().fg(theme.error)
                }
            } else if pos == typed_len {
                caret_style
            } else {
                Style::new().fg(theme.sub)
            };
            set_cell(p.buf, x, y, ch as char, style);
        }

        let extra_style = Style::new()
            .fg(theme.error)
            .add_modifier(Modifier::UNDERLINED);
        for (pos, &ch) in typed_bytes.iter().enumerate().skip(target_bytes.len()) {
            let x = base_x + pos as u16;
            if x >= right {
                break;
            }
            set_cell(p.buf, x, y, ch as char, extra_style);
        }

        // Once the whole word is typed the caret steps onto the separator
        // column (or past the extras) instead of covering a letter.
        if typed_len >= target_bytes.len() {
            let x = base_x + typed_len as u16;
            if x < right {
                set_cell(p.buf, x, y, ' ', caret_style);
            }
        }
        return;
    }

    // Words not reached yet: quiet on inactive lines, bolder on the active line.
    let style = if is_current_line {
        Style::new().fg(theme.sub).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(theme.muted)
    };
    for (pos, &ch) in target_bytes.iter().enumerate() {
        let x = base_x + pos as u16;
        if x >= right {
            break;
        }
        set_cell(p.buf, x, y, ch as char, style);
    }
}

fn set_cell(buf: &mut Buffer, x: u16, y: u16, ch: char, style: Style) {
    let cell = &mut buf[(x, y)];
    cell.set_char(ch);
    cell.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{render, row_text, test_app};
    use super::*;
    use crate::app::Screen;
    use crate::content::{GeneratedTest, Quote, QuoteLength, TestSettings};
    use crate::engine::TypingTest;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
    use ratatui::layout::Rect;
    use std::time::Instant;

    fn settings(mode: Mode) -> TestSettings {
        TestSettings {
            mode,
            time_secs: 30,
            word_count: 25,
            quote_length: QuoteLength::Short,
            punctuation: false,
            numbers: false,
        }
    }

    fn app_with(words: &[&str], mode: Mode) -> App {
        let mut app = test_app(21);
        app.config.mode = mode;
        let settings = settings(mode);
        let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        app.test = Some(TypingTest::new(
            settings,
            GeneratedTest { words, quote: None },
        ));
        app.screen = Screen::Typing;
        app
    }

    fn press(app: &mut App, ch: char, now: Instant) {
        let event = KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE);
        assert_eq!(event.kind, KeyEventKind::Press);
        app.handle_key(event, now);
    }

    fn all_text(buf: &Buffer) -> String {
        (0..buf.area.height)
            .map(|y| row_text(buf, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Locate the first occurrence of `needle` on screen and return the cell
    /// position of its first glyph.
    /// Locate the first occurrence of `needle` on screen and return the
    /// display column of its first glyph. The byte offset is converted because
    /// chrome glyphs can take more than one byte.
    fn find_text_pos(buf: &Buffer, needle: &str) -> (u16, u16) {
        for y in 0..buf.area.height {
            let row = row_text(buf, y);
            if let Some(byte_idx) = row.find(needle) {
                let col = row[..byte_idx].chars().count() as u16;
                return (col, y);
            }
        }
        panic!("{needle:?} not found on screen:\n{}", all_text(buf));
    }

    #[test]
    fn wrap_lengths_flows_words_and_wraps_exactly_at_the_edge() {
        // 56 columns: "alpha" is 5 wide, so "alpha " repeated 9 times is 53
        // columns; a tenth word (59 columns) must wrap to the next line.
        let layout = wrap_lengths(&[5; 20], 56);
        assert_eq!(layout.lines.len(), 3);
        assert_eq!(layout.lines[0].len(), 9);
        assert_eq!(layout.lines[1].len(), 9);
        assert_eq!(layout.lines[2].len(), 2);
        assert_eq!(layout.lines[0][0].col, 0);
        assert_eq!(layout.lines[0][1].col, 6);
        assert_eq!(layout.lines[0][8].col, 48);
        assert_eq!(layout.lines[1][0].word, 9);
        assert_eq!(layout.lines[1][0].col, 0);
        assert_eq!(layout.word_line[9], 1);
        assert_eq!(layout.lines[2][0].word, 18);
        assert_eq!(layout.lines[2][0].col, 0);

        // Exact fit stays on one line: 9 * 5 + 8 = 53; 10 * 5 + 9 = 59.
        let exact = wrap_lengths(&[4, 4, 4], 14); // 4 + 1 + 4 + 1 + 4 = 14
        assert_eq!(exact.lines.len(), 1);
        assert_eq!(exact.lines[0][2].col, 10);
        let tight = wrap_lengths(&[4, 4, 4], 13);
        assert_eq!(tight.lines.len(), 2);
        assert_eq!(tight.lines[1][0].word, 2);
        assert_eq!(tight.lines[1][0].col, 0);

        // A single oversized word starts its own line and is not dropped.
        let long = wrap_lengths(&[3, 80, 3], 20);
        assert_eq!(long.lines.len(), 3);
        assert_eq!(long.lines[1][0].word, 1);
        assert_eq!(long.lines[1][0].col, 0);
        assert_eq!(long.lines[2][0].word, 2);
        assert_eq!(long.lines[2][0].col, 0);
    }

    #[test]
    fn typing_screen_shows_context_caret_and_live_hint_before_start() {
        let app = app_with(&["hello", "world", "again"], Mode::Words);
        let buf = render(&app, 64, 20);
        let text = all_text(&buf);
        assert!(text.contains("hello"));
        assert!(text.contains("world"));
        assert!(text.contains("start typing to begin"), "{text}");
        assert!(text.contains("words 25"), "{text}");
        assert!(text.contains("0/3"), "{text}");
        assert!(text.contains("backspace fixes typos"), "{text}");

        // The caret sits on the very first letter as a sleek underline.
        let theme = app.config.theme();
        let (x, y) = find_text_pos(&buf, "hello");
        let cell = &buf[(x, y)];
        assert!(
            cell.modifier.contains(ratatui::style::Modifier::UNDERLINED),
            "caret not underlined\n{text}"
        );
        assert_ne!(cell.fg, theme.sub);
        assert_ne!(cell.fg, theme.muted);
    }

    #[test]
    fn typed_letters_correct_errors_and_caret_styles() {
        let mut app = app_with(&["abc", "de"], Mode::Words);
        let now = Instant::now();
        let theme = app.config.theme();
        press(&mut app, 'a', now);
        press(&mut app, 'x', now + Duration::from_millis(600));
        let buf = render(&app, 64, 20);

        // Find the word row (the row that still holds the target word).
        let (start, row) = find_text_pos(&buf, "abc");
        let cell_a = &buf[(start, row)];
        let cell_b = &buf[(start + 1, row)];
        let cell_c = &buf[(start + 2, row)];
        assert_eq!(cell_a.symbol(), "a");
        assert_eq!(cell_a.fg, theme.text);
        assert_eq!(cell_a.bg, theme.bg);
        assert_eq!(cell_b.symbol(), "b");
        assert_eq!(cell_b.fg, theme.error);
        assert_eq!(cell_c.symbol(), "c");
        // Caret has moved on to the third letter (sleek underline).
        assert!(
            cell_c
                .modifier
                .contains(ratatui::style::Modifier::UNDERLINED)
        );
        assert_ne!(cell_c.fg, theme.sub);

        // Untouched words use the quiet sub colour.
        let rest = row_text(&buf, row);
        let de_col = rest.find("de").unwrap() as u16;
        assert_eq!(buf[(de_col, row)].fg, theme.sub);
    }

    #[test]
    fn caret_steps_to_separator_when_word_is_complete() {
        let mut app = app_with(&["ab", "cd"], Mode::Words);
        let now = Instant::now();
        let theme = app.config.theme();
        press(&mut app, 'a', now);
        press(&mut app, 'b', now + Duration::from_millis(700));
        let buf = render(&app, 64, 20);
        let (start, row) = find_text_pos(&buf, "ab cd");
        // Separator column after "ab" carries the sleek caret.
        let caret = &buf[(start + 2, row)];
        assert_eq!(caret.symbol(), " ");
        assert!(
            caret
                .modifier
                .contains(ratatui::style::Modifier::UNDERLINED)
        );
        assert_ne!(caret.fg, theme.sub);
        assert_eq!(buf[(start + 3, row)].symbol(), "c");
        assert!(
            !buf[(start + 3, row)]
                .modifier
                .contains(ratatui::style::Modifier::UNDERLINED)
        );
    }

    #[test]
    fn extra_characters_are_underlined_and_shift_the_rest_of_the_word() {
        let mut app = app_with(&["go", "now"], Mode::Words);
        let now = Instant::now();
        let theme = app.config.theme();
        for (i, ch) in "goxy".chars().enumerate() {
            press(&mut app, ch, now + Duration::from_millis(i as u64 * 100));
        }
        let buf = render(&app, 64, 20);
        let (start, row) = find_text_pos(&buf, "goxy now");
        assert_eq!(buf[(start, row)].fg, theme.text);
        assert_eq!(buf[(start + 1, row)].fg, theme.text);
        assert_eq!(buf[(start + 2, row)].symbol(), "x");
        assert_eq!(buf[(start + 2, row)].fg, theme.error);
        assert!(
            buf[(start + 2, row)]
                .modifier
                .contains(Modifier::UNDERLINED)
        );
        assert_eq!(buf[(start + 3, row)].symbol(), "y");
        assert!(
            buf[(start + 3, row)]
                .modifier
                .contains(Modifier::UNDERLINED)
        );
        // Caret waits after the extras, and the next word starts after it.
        let caret = &buf[(start + 4, row)];
        assert!(caret.modifier.contains(Modifier::UNDERLINED));
        assert_ne!(caret.fg, theme.sub);
        assert_eq!(buf[(start + 5, row)].symbol(), "n");
    }

    #[test]
    fn viewport_is_three_lines_and_follows_the_current_line() {
        let words = vec!["alpha"; 30];
        let mut app = app_with(&words, Mode::Words);
        let now = Instant::now();
        let theme = app.config.theme();
        // 60 columns gives a 56 column content area: 9 words per line, so
        // lines are [0..9), [9..18), [18..27), [27..30).
        let layout = wrap_lengths(&[5; 30], 56);
        assert_eq!(layout.lines.len(), 4);
        assert_eq!(layout.word_line[9], 1);
        assert_eq!(layout.word_line[18], 2);

        // Advance to word 18 (third line) and check the caret row/column.
        for word in 0..18 {
            for ch in "alpha".chars() {
                press(&mut app, ch, now);
            }
            press(&mut app, ' ', now);
            let _ = word;
        }
        assert_eq!(app.test.as_ref().unwrap().current, 18);
        let buf = render(&app, 60, 20);
        // Current line 2, total 4 lines, so the window is lines 1, 2, 3.
        // Words 9..18 fill the first visible row: 9 words of 5 chars + spaces.
        let rows_with_words: Vec<u16> = (0..20)
            .filter(|&y| row_text(&buf, y).contains("alpha"))
            .collect();
        assert_eq!(rows_with_words.len(), 3, "expected three word rows");
        let first_row = rows_with_words[0];
        let _ = first_row;
        // The caret is at the start of the second visible row (current line).
        let caret_row = rows_with_words[1];
        let content_x = (60 - 56) / 2;
        let caret = &buf[(content_x, caret_row)];
        assert!(caret.modifier.contains(Modifier::UNDERLINED));
        assert_ne!(caret.fg, theme.sub);
        assert_eq!(caret.symbol(), "a");
        // First visible row begins with a committed word (text colour), not caret.
        assert!(
            !buf[(content_x, rows_with_words[0])]
                .modifier
                .contains(Modifier::UNDERLINED)
        );
    }

    #[test]
    fn live_stats_appear_after_the_first_key_and_can_be_disabled() {
        let mut app = app_with(&["abcd"], Mode::Time);
        app.config.live_stats = true;
        let now = Instant::now();
        press(&mut app, 'a', now);

        // 1 correct key in 6 seconds is 2 wpm; 24 seconds remain.
        let later = now + Duration::from_secs(6);
        let mut buf = Buffer::empty(Rect::new(0, 0, 64, 20));
        crate::ui::draw(&mut buf, &app, later);
        let text = all_text(&buf);
        assert!(text.contains("2 wpm"), "{text}");
        assert!(text.contains("100% acc"), "{text}");
        assert!(text.contains("00:24"), "timer should count down\n{text}");
        assert!(!text.contains("start typing to begin"));

        app.config.live_stats = false;
        crate::ui::draw(&mut buf, &app, later);
        let text = all_text(&buf);
        assert!(!text.contains("100% acc"), "{text}");
        assert!(text.contains("00:24"));
    }

    #[test]
    fn timed_urgency_turns_the_clock_red() {
        let mut app = app_with(&["abcd"], Mode::Time);
        let now = Instant::now();
        press(&mut app, 'a', now);
        let buf = render(&app, 64, 20);
        let theme = app.config.theme();
        let (x, y) = find_text_pos(&buf, "00:30");
        assert_eq!(buf[(x, y)].fg, theme.accent);

        let mut late = buf;
        crate::ui::draw(&mut late, &app, now + Duration::from_secs(26));
        let (x, y) = find_text_pos(&late, "00:04"); // 4 seconds remaining
        assert_eq!(late[(x, y)].fg, theme.error);
    }

    #[test]
    fn quote_mode_shows_the_attribution() {
        let mut app = test_app(22);
        app.config.mode = Mode::Quote;
        let quote = Quote {
            text: "stay hungry stay foolish",
            author: "Whole Earth Catalog",
        };
        let words: Vec<String> = quote.text.split(' ').map(str::to_owned).collect();
        app.test = Some(TypingTest::new(
            settings(Mode::Quote),
            GeneratedTest {
                words,
                quote: Some(quote),
            },
        ));
        app.screen = Screen::Typing;
        let buf = render(&app, 64, 20);
        let text = all_text(&buf);
        assert!(text.contains("— Whole Earth Catalog"), "{text}");
        assert!(text.contains("quote short"));
        assert!(text.contains("stay hungry stay foolish"));
    }

    #[test]
    fn header_shows_active_modifiers() {
        let mut app = app_with(&["abc"], Mode::Words);
        {
            let test = app.test.as_mut().unwrap();
            test.settings.punctuation = true;
            test.settings.numbers = true;
        }
        let buf = render(&app, 64, 20);
        let text = all_text(&buf);
        assert!(
            text.contains("words 25  ·  punctuation  ·  numbers"),
            "{text}"
        );
    }
}
