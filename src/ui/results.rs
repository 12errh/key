//! Results screen: hero WPM card, secondary stats and a speed chart.

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use crate::app::{App, ResultsView};
use crate::engine::{GraphPoint, TestResult};

use super::{Painter, centered_top, draw_frame, draw_hints, draw_note, fill_rect, span_width};

/// Lower blocks used to draw a bar at one-eighth-cell resolution. `█` is the
/// eighth level and is handled separately.
const EIGHTHS: [&str; 7] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇"];

pub(crate) fn draw(p: &mut Painter, app: &App) {
    let Some(view) = &app.results else {
        return;
    };
    let result = &view.result;

    // Footer.
    let footer_y = p.footer_top();
    draw_hints(
        p,
        footer_y,
        &[
            ("tab / enter", "next test"),
            ("esc", "home"),
            ("^T", "theme"),
            ("^C", "quit"),
        ],
    );
    draw_note(
        p,
        footer_y + 1,
        "★ marks a new personal best for this mode and length",
    );

    // Vertical rhythm: heading, gap, three-row card, stats, characters, gap,
    // chart legend, chart plot. The plot grows when the terminal is taller.
    let top = p.body_top();
    let bottom = p.body_bottom();
    let avail = bottom.saturating_sub(top);
    let graph_h = if avail >= 24 {
        8
    } else if avail >= 21 {
        7
    } else if avail >= 18 {
        6
    } else {
        5
    };
    let content_h = 9 + graph_h;
    let start = centered_top(top, bottom, content_h);
    let heading_y = start;
    let card_y = start + 2;
    let stats_y = card_y + 3;
    let chars_y = stats_y + 1;
    let weak_y = chars_y + 1;
    let legend_y = chars_y + 2;
    let plot_y = legend_y + 1;

    draw_heading(p, view, heading_y);
    draw_hero(p, view, card_y);
    draw_stats(p, result, stats_y);
    draw_chars(p, result, chars_y);
    draw_weak_keys(p, result, weak_y);
    draw_legend(p, result, legend_y);
    draw_graph(p, result, plot_y, graph_h);
}

fn draw_heading(p: &mut Painter, view: &ResultsView, y: u16) {
    let theme = p.theme;
    let right = p.right();
    let badge_owned = view.previous_best.map(|best| format!("best {best:.0} wpm"));
    let (badge, badge_style) = if view.is_personal_best {
        (
            "★ new personal best",
            Style::new().fg(theme.accent).add_modifier(Modifier::BOLD),
        )
    } else if let Some(text) = &badge_owned {
        (text.as_str(), Style::new().fg(theme.muted))
    } else {
        ("", Style::new().fg(theme.muted))
    };
    let badge_w = span_width(badge);
    let left_limit = p.w.saturating_sub(badge_w + 2);

    let title_style = Style::new().fg(theme.text).add_modifier(Modifier::BOLD);
    let dot_style = Style::new().fg(theme.muted);
    let desc_style = Style::new().fg(theme.sub);

    let max = left_limit.min(right.saturating_sub(p.x));
    let mut x = p.put(p.x, y, max, "results", title_style);
    if badge_w > 0 && badge_w <= p.w {
        p.put(right - badge_w, y, badge_w, badge, badge_style);
    }
    let sep = "  ·  ";
    let descriptor = &view.result.descriptor;
    let limit = p.x + left_limit;
    if x + span_width(sep) + span_width(descriptor) <= limit {
        x = p.put(x, y, limit - x, sep, dot_style);
        p.put(x, y, limit - x, descriptor, desc_style);
    }
}

fn draw_hero(p: &mut Painter, view: &ResultsView, y: u16) {
    let theme = p.theme;
    let rect = Rect::new(p.x, y, p.w, 3);
    fill_rect(p, rect, Style::new().bg(theme.panel));
    draw_frame(p, rect, Style::new().fg(theme.accent).bg(theme.panel));

    let result = &view.result;
    let inner_left = p.x + 2;
    let inner_right = p.right() - 2;
    if inner_right <= inner_left + 4 {
        return;
    }
    let wpm = format!("{:.0}", result.wpm);
    let number_style = Style::new()
        .fg(theme.accent)
        .bg(theme.panel)
        .add_modifier(Modifier::BOLD);
    let unit_style = Style::new().fg(theme.sub).bg(theme.panel);

    let max = inner_right - inner_left;
    let x = p.put(inner_left, y + 1, max, &wpm, number_style);
    let max = inner_right.saturating_sub(x);
    let x = p.put(x, y + 1, max, " wpm", unit_style);

    let meta = format!("{}  ·  run {}", result.descriptor, view.tests_for_mode);
    let meta_w = span_width(&meta);
    if meta_w > 0 && x + 2 + meta_w <= inner_right {
        p.put(
            inner_right - meta_w,
            y + 1,
            meta_w,
            &meta,
            Style::new().fg(theme.sub).bg(theme.panel),
        );
    }
}

fn draw_stats(p: &mut Painter, result: &TestResult, y: u16) {
    let theme = p.theme;
    let items = [
        ("accuracy", format_accuracy(result.accuracy), theme.text),
        ("raw", format!("{:.0}", result.raw), theme.text),
        (
            "consistency",
            format_consistency(result.consistency),
            theme.text,
        ),
        ("time", format_seconds(result.duration_secs), theme.text),
    ];
    draw_metric_row(p, y, &items);
}

fn draw_chars(p: &mut Painter, result: &TestResult, y: u16) {
    let theme = p.theme;
    let color = |count: u32, highlight: Color| {
        if count > 0 { highlight } else { theme.muted }
    };
    let items = [
        (
            "correct",
            result.chars_correct.to_string(),
            color(result.chars_correct, theme.success),
        ),
        (
            "incorrect",
            result.chars_incorrect.to_string(),
            color(result.chars_incorrect, theme.error),
        ),
        (
            "extra",
            result.chars_extra.to_string(),
            color(result.chars_extra, theme.error),
        ),
        (
            "missed",
            result.chars_missed.to_string(),
            color(result.chars_missed, theme.error),
        ),
    ];
    draw_metric_row(p, y, &items);
}

fn draw_weak_keys(p: &mut Painter, result: &TestResult, y: u16) {
    let theme = p.theme;
    let label_style = Style::new().fg(theme.muted);
    let x = p.put_left(y, "weak keys", label_style);
    let max = p.right().saturating_sub(x);
    if result.weak_keys.is_empty() {
        let _ = p.put(
            x,
            y,
            max.saturating_sub(1),
            " none",
            Style::new().fg(theme.muted),
        );
        return;
    }
    let text = result
        .weak_keys
        .iter()
        .take(8)
        .map(|(ch, count)| format!(" {ch}×{count}"))
        .collect::<String>();
    let style = Style::new().fg(theme.error).add_modifier(Modifier::BOLD);
    let _ = p.put(x, y, max, &text, style);
}

/// One row of "label value" metrics, justified across the content column.
fn draw_metric_row(p: &mut Painter, y: u16, items: &[(&str, String, Color)]) {
    if items.is_empty() {
        return;
    }
    let theme = p.theme;
    let widths: Vec<u16> = items
        .iter()
        .map(|(label, value, _)| span_width(label) + 1 + span_width(value))
        .collect();
    let items_w: u16 = widths.iter().sum();
    let n = items.len() as u16;
    let gap = if n > 1 && items_w < p.w {
        ((p.w - items_w) / (n - 1)).clamp(1, 8)
    } else {
        1
    };
    let total = items_w + gap * (n - 1);
    let mut x = if total <= p.w {
        p.x + (p.w - total) / 2
    } else {
        p.x
    };
    let label_style = Style::new().fg(theme.muted);
    for (i, (label, value, color)) in items.iter().enumerate() {
        if i > 0 {
            x = x.saturating_add(gap);
        }
        let max = p.right().saturating_sub(x);
        let x1 = p.put(x, y, max, label, label_style);
        let max = p.right().saturating_sub(x1);
        let x2 = p.put(x1, y, max, " ", label_style);
        let max = p.right().saturating_sub(x2);
        let value_style = Style::new().fg(*color).add_modifier(Modifier::BOLD);
        x = p.put(x2, y, max, value, value_style);
    }
}

fn draw_legend(p: &mut Painter, result: &TestResult, y: u16) {
    let theme = p.theme;
    let right = p.right();
    let total_errors: u32 = result.graph.iter().map(|point| point.errors).sum();
    let peak_wpm = result
        .graph
        .iter()
        .map(|point| point.wpm)
        .fold(0.0_f64, f64::max);
    let summary = format!(
        "{} · peak {:.0} wpm",
        format_seconds(result.duration_secs),
        peak_wpm
    );
    let summary_w = span_width(&summary);

    let entries: [(&str, Color, Option<u32>); 3] = [
        ("wpm", theme.accent, None),
        ("raw", theme.alt, None),
        ("errors", theme.error, Some(total_errors)),
    ];
    let mut legend_w = 0u16;
    for (i, (name, _, count)) in entries.iter().enumerate() {
        if i > 0 {
            legend_w += 3;
        }
        legend_w += 1 + 1 + span_width(name);
        if let Some(c) = count {
            legend_w += 1 + c.to_string().len() as u16;
        }
    }
    if legend_w + 2 + summary_w <= p.w {
        p.put(
            right - summary_w,
            y,
            summary_w,
            &summary,
            Style::new().fg(theme.muted),
        );
    }

    let mut x = p.x;
    let dot_style_for = |color: Color| Style::new().fg(color);
    let name_style = Style::new().fg(theme.sub);
    for (i, (name, color, count)) in entries.iter().enumerate() {
        if i > 0 {
            x += 3;
        }
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, "●", dot_style_for(*color));
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, " ", name_style);
        let max = right.saturating_sub(x);
        x = p.put(x, y, max, name, name_style);
        if let Some(c) = count {
            let max = right.saturating_sub(x);
            x = p.put(x, y, max, " ", name_style);
            let text = c.to_string();
            let max = right.saturating_sub(x);
            x = p.put(x, y, max, &text, name_style);
        }
    }
}

// ---------------------------------------------------------------------------
// Speed chart
// ---------------------------------------------------------------------------

fn draw_graph(p: &mut Painter, result: &TestResult, plot_y: u16, plot_h: u16) {
    let theme = p.theme;
    let points = &result.graph;
    if points.is_empty() || plot_h < 2 {
        return;
    }
    let peak = points
        .iter()
        .map(|point| point.wpm.max(point.raw))
        .fold(0.0_f64, f64::max);
    let scale = nice_scale(peak);
    let scale_label = format!("{scale:.0}");
    let scale_w = span_width(&scale_label);
    let axis_w = scale_w + 2;
    if axis_w + 8 > p.w {
        return;
    }
    let plot_x = p.x + axis_w;
    let plot_right = p.right();
    let plot_w = plot_right - plot_x;
    let bottom_y = plot_y + plot_h - 1;

    // Axis labels, right-aligned in the gutter to the left of the plot.
    let axis_style = Style::new().fg(theme.muted);
    let lx = plot_x - 1 - scale_w;
    p.put(lx, plot_y, scale_w, &scale_label, axis_style);
    p.put(plot_x - 2, bottom_y, 2, "0", axis_style);

    // Baseline.
    for x in plot_x..plot_right {
        let cell = &mut p.buf[(x, bottom_y)];
        cell.set_symbol("─");
        cell.set_style(Style::new().fg(theme.surface));
    }

    // Grouped bars: one accent column for net WPM and one alt column for raw
    // WPM, with a one-column gap between groups when there is room.
    let group_w: u16 = if plot_w >= 36 { 3 } else { 2 };
    let max_buckets = (plot_w / group_w).max(1) as usize;
    let buckets = points.len().min(max_buckets).max(1);
    let samples = resample(points, buckets);
    let bar_rows = plot_h - 1;

    for (b, point) in samples.iter().enumerate() {
        let gx = plot_x + b as u16 * group_w;
        if gx >= plot_right {
            break;
        }
        draw_bar(p, gx, bar_rows, bottom_y, point.wpm, scale, theme.accent);
        if gx + 1 < plot_right {
            draw_bar(p, gx + 1, bar_rows, bottom_y, point.raw, scale, theme.alt);
        }
        if point.errors > 0 && gx + 1 < plot_right {
            let cell = &mut p.buf[(gx + 1, bottom_y)];
            cell.set_symbol("•");
            cell.set_style(Style::new().fg(theme.error).add_modifier(Modifier::BOLD));
        }
    }
}

fn draw_bar(
    p: &mut Painter,
    x: u16,
    bar_rows: u16,
    bottom_y: u16,
    value: f64,
    scale: f64,
    color: Color,
) {
    if bar_rows == 0 || value <= 0.0 || scale <= 0.0 {
        return;
    }
    let units = value / scale * bar_rows as f64;
    let style = Style::new().fg(color);
    for i in 0..bar_rows {
        let remaining = units - i as f64;
        if remaining <= 0.0 {
            break;
        }
        let glyph = if remaining >= 1.0 {
            "█"
        } else {
            let idx = (remaining * 8.0).round() as usize;
            if idx == 0 {
                continue;
            }
            if idx >= 8 { "█" } else { EIGHTHS[idx - 1] }
        };
        let y = bottom_y - 1 - i;
        let cell = &mut p.buf[(x, y)];
        cell.set_symbol(glyph);
        cell.set_style(style);
    }
}

/// Average adjacent graph points into `buckets` display columns.
fn resample(points: &[GraphPoint], buckets: usize) -> Vec<GraphPoint> {
    let n = points.len();
    if n == 0 || buckets == 0 {
        return Vec::new();
    }
    let buckets = buckets.min(n);
    (0..buckets)
        .map(|b| {
            let start = b * n / buckets;
            let end = (((b + 1) * n / buckets).max(start + 1)).min(n);
            let slice = &points[start..end];
            let count = slice.len() as f64;
            GraphPoint {
                wpm: slice.iter().map(|point| point.wpm).sum::<f64>() / count,
                raw: slice.iter().map(|point| point.raw).sum::<f64>() / count,
                errors: slice.iter().map(|point| point.errors).sum(),
            }
        })
        .collect()
}

/// Round a speed up to a friendly axis maximum.
fn nice_scale(max: f64) -> f64 {
    if !max.is_finite() || max <= 20.0 {
        return 20.0;
    }
    let step = if max <= 60.0 {
        10.0
    } else if max <= 160.0 {
        20.0
    } else {
        50.0
    };
    ((max / step).ceil() * step).max(20.0)
}

// ---------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------

fn format_accuracy(value: f64) -> String {
    if value >= 99.95 {
        "100%".to_owned()
    } else {
        format!("{value:.1}%")
    }
}

fn format_consistency(value: f64) -> String {
    if value >= 99.5 {
        "100%".to_owned()
    } else {
        format!("{value:.0}%")
    }
}

fn format_seconds(seconds: f64) -> String {
    if seconds >= 10.0 {
        format!("{seconds:.0}s")
    } else {
        format!("{seconds:.1}s")
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{render, row_text, test_app};
    use super::*;
    use crate::app::Screen;
    use crate::content::{Mode, QuoteLength};
    use crate::engine::TestResult;

    fn sample_graph() -> Vec<GraphPoint> {
        vec![
            GraphPoint {
                wpm: 60.0,
                raw: 66.0,
                errors: 0,
            },
            GraphPoint {
                wpm: 75.0,
                raw: 82.0,
                errors: 1,
            },
            GraphPoint {
                wpm: 90.0,
                raw: 96.0,
                errors: 0,
            },
            GraphPoint {
                wpm: 84.0,
                raw: 104.0,
                errors: 2,
            },
            GraphPoint {
                wpm: 78.0,
                raw: 88.0,
                errors: 0,
            },
            GraphPoint {
                wpm: 88.0,
                raw: 92.0,
                errors: 0,
            },
        ]
    }

    fn sample_result() -> TestResult {
        TestResult {
            descriptor: "time 30".to_owned(),
            mode: Mode::Time,
            wpm: 84.4,
            raw: 91.6,
            accuracy: 97.3,
            consistency: 82.6,
            duration_secs: 30.0,
            chars_correct: 211,
            chars_incorrect: 5,
            chars_extra: 1,
            chars_missed: 3,
            correct_keys: 211,
            incorrect_keys: 6,
            weak_keys: vec![('e', 2), ('r', 1)],
            quote: None,
            graph: sample_graph(),
            finished_unix: 1_700_000_000,
        }
    }

    fn results_app(view: ResultsView) -> App {
        let mut app = test_app(31);
        app.config.mode = view.result.mode;
        app.results = Some(view);
        app.test = None;
        app.screen = Screen::Results;
        app.dirty = true;
        app
    }

    fn sample_view() -> ResultsView {
        ResultsView {
            result: sample_result(),
            is_personal_best: true,
            previous_best: None,
            tests_for_mode: 12,
        }
    }

    fn all_text(buf: &ratatui::buffer::Buffer) -> String {
        (0..buf.area.height)
            .map(|y| row_text(buf, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Locate the first occurrence of `needle` on screen and return the
    /// display column of its first glyph. `needle` is ASCII; the byte offset
    /// must be converted because chrome glyphs like `│` take three bytes.
    fn find(buf: &ratatui::buffer::Buffer, needle: &str) -> (u16, u16) {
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
    fn results_show_all_headline_metrics() {
        let app = results_app(sample_view());
        for (w, h) in [(60, 20), (64, 20), (80, 24), (120, 40)] {
            let buf = render(&app, w, h);
            let text = all_text(&buf);
            for needle in [
                "results",
                "time 30",
                "★ new personal best",
                "84 wpm",
                "accuracy 97.3%",
                "raw 92",
                "consistency 83%",
                "time 30s",
                "correct 211",
                "incorrect 5",
                "extra 1",
                "missed 3",
                "weak keys",
                "e×2",
                "wpm",
                "raw",
                "errors 3",
                "peak 90 wpm",
                "tab / enter",
                "next test",
                "30s",
            ] {
                assert!(text.contains(needle), "{w}x{h}: missing {needle:?}\n{text}");
            }
            assert!(!text.contains("terminal too small"));
            // Every painted glyph stays inside the content column.
            let content_w = (w - 4).min(72);
            let left = (w - content_w) / 2;
            let right = left + content_w;
            for y in 0..h {
                for x in 0..w {
                    let symbol = buf[(x, y)].symbol();
                    if symbol != " " && symbol != "─" && symbol != "─" {
                        let inside = (x >= left && x < right) || y == 0;
                        assert!(
                            inside,
                            "{w}x{h}: glyph {symbol:?} outside column at {x},{y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn non_personal_best_shows_the_previous_best_instead_of_a_star() {
        let mut view = sample_view();
        view.is_personal_best = false;
        view.previous_best = Some(91.0);
        let app = results_app(view);
        let buf = render(&app, 64, 20);
        let text = all_text(&buf);
        assert!(text.contains("best 91 wpm"), "{text}");
        assert!(!text.contains("★ new personal best"), "{text}");
        // The footer legend still explains what the star means.
        assert!(text.contains("★ marks a new personal best"));
    }

    #[test]
    fn hero_card_wpm_uses_the_accent_and_panel_colours() {
        let app = results_app(sample_view());
        let theme = app.config.theme();
        let buf = render(&app, 72, 24);
        let (x, y) = find(&buf, "84 wpm");
        // The digits are on the card's middle row, painted accent-on-panel.
        assert_eq!(
            buf[(x, y)].symbol(),
            "8",
            "found at {x},{y}\n{}",
            all_text(&buf)
        );
        assert_eq!(buf[(x, y)].fg, theme.accent);
        assert_eq!(buf[(x, y)].bg, theme.panel);
        assert!(buf[(x, y)].modifier.contains(Modifier::BOLD));
        // The space before the number column is inside the card.
        let card_y = y - 1;
        assert_eq!(buf[(x - 2, card_y)].symbol(), "╭");
        assert_eq!(buf[(x - 2, card_y)].fg, theme.accent);
        assert_eq!(buf[(x - 2, card_y)].bg, theme.panel);
        assert_eq!(buf[(x - 2, card_y + 2)].symbol(), "╰");
        // Card meta sits on the right side.
        let row = row_text(&buf, y);
        assert!(row.contains("time 30  ·  run 12"), "{row}");
    }

    #[test]
    fn chart_draws_wpm_and_raw_bars_with_error_markers() {
        let app = results_app(sample_view());
        let theme = app.config.theme();
        let buf = render(&app, 72, 24);
        let mut accent_bars = 0;
        let mut alt_bars = 0;
        let mut error_dots = 0;
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                let cell = &buf[(x, y)];
                if cell.fg == theme.accent
                    && matches!(cell.symbol(), "█" | "▁" | "▂" | "▃" | "▄" | "▅" | "▆" | "▇")
                {
                    accent_bars += 1;
                }
                if cell.fg == theme.alt
                    && matches!(cell.symbol(), "█" | "▁" | "▂" | "▃" | "▄" | "▅" | "▆" | "▇")
                {
                    alt_bars += 1;
                }
                if cell.fg == theme.error && cell.symbol() == "•" {
                    error_dots += 1;
                }
            }
        }
        assert!(accent_bars > 0, "no net wpm bars drawn");
        assert!(alt_bars > 0, "no raw wpm bars drawn");
        // Two buckets carry errors (1 + 2) and buckets are resampled, so at
        // least one and at most four error dots appear on the baseline.
        assert!((1..=4).contains(&error_dots), "error dots: {error_dots}");
        // Axis labels: scale is 120 for a 104 peak, with zero at the baseline.
        let text = all_text(&buf);
        assert!(text.contains("120"), "{text}");
        assert!(text.contains("errors 3"), "{text}");
    }

    #[test]
    fn graph_scales_up_with_terminal_height() {
        let app = results_app(sample_view());
        let theme = app.config.theme();
        let count_bars = |h: u16| {
            let buf = render(&app, 72, h);
            let mut total = 0;
            for y in 0..buf.area.height {
                for x in 0..buf.area.width {
                    if buf[(x, y)].fg == theme.accent && buf[(x, y)].symbol() == "█" {
                        total += 1;
                    }
                }
            }
            total
        };
        let small = count_bars(20);
        let tall = count_bars(34);
        assert!(
            tall > small,
            "taller terminal should grow the chart ({small} vs {tall})"
        );
    }

    #[test]
    fn zeros_and_extremes_render_without_panicking() {
        let mut view = sample_view();
        view.result = TestResult {
            descriptor: "quote medium".to_owned(),
            mode: Mode::Quote,
            wpm: 0.0,
            raw: 0.0,
            accuracy: 100.0,
            consistency: 0.0,
            duration_secs: 0.0,
            chars_correct: 0,
            chars_incorrect: 0,
            chars_extra: 0,
            chars_missed: 0,
            correct_keys: 0,
            incorrect_keys: 0,
            weak_keys: vec![],
            quote: None,
            graph: vec![
                GraphPoint {
                    wpm: 0.0,
                    raw: 0.0,
                    errors: 0,
                },
                GraphPoint {
                    wpm: 0.0,
                    raw: 0.0,
                    errors: 0,
                },
            ],
            finished_unix: 0,
        };
        view.is_personal_best = false;
        view.previous_best = None;
        view.tests_for_mode = 1;
        let app = results_app(view);
        let buf = render(&app, 60, 20);
        let text = all_text(&buf);
        assert!(text.contains("accuracy 100%"), "{text}");
        assert!(text.contains("errors 0"), "{text}");
        assert!(text.contains("quote medium"), "{text}");
        assert!(text.contains("0 wpm"), "{text}");

        let mut view = sample_view();
        view.result.descriptor = "quote long".to_owned();
        view.result.mode = Mode::Quote;
        view.result.wpm = 253.0;
        view.result.raw = 281.0;
        view.result.accuracy = 99.96;
        view.result.consistency = 99.7;
        view.result.duration_secs = 120.04;
        view.result.chars_correct = 1200;
        view.result.chars_incorrect = 12;
        view.result.chars_extra = 4;
        view.result.chars_missed = 9;
        view.tests_for_mode = 1234;
        view.result.graph = (0..60)
            .map(|i| GraphPoint {
                wpm: 180.0 + i as f64 * 2.0,
                raw: 200.0 + i as f64 * 2.0,
                errors: (i % 3) as u32,
            })
            .collect();
        let app = results_app(view);
        let buf = render(&app, 60, 20);
        let text = all_text(&buf);
        for needle in [
            "accuracy 100%",
            "consistency 100%",
            "time 120s",
            "run 1234",
            "peak 298 wpm",
            "errors 60",
        ] {
            assert!(text.contains(needle), "missing {needle:?}\n{text}");
        }
    }

    #[test]
    fn resample_averages_series_and_sums_errors() {
        let points = vec![
            GraphPoint {
                wpm: 10.0,
                raw: 20.0,
                errors: 1,
            },
            GraphPoint {
                wpm: 20.0,
                raw: 30.0,
                errors: 0,
            },
            GraphPoint {
                wpm: 50.0,
                raw: 60.0,
                errors: 2,
            },
            GraphPoint {
                wpm: 70.0,
                raw: 80.0,
                errors: 3,
            },
        ];
        let out = resample(&points, 2);
        assert_eq!(out.len(), 2);
        assert!((out[0].wpm - 15.0).abs() < 1e-9);
        assert!((out[0].raw - 25.0).abs() < 1e-9);
        assert_eq!(out[0].errors, 1);
        assert!((out[1].wpm - 60.0).abs() < 1e-9);
        assert!((out[1].raw - 70.0).abs() < 1e-9);
        assert_eq!(out[1].errors, 5);
        // Asking for more buckets than points never panics or invents data.
        assert_eq!(resample(&points, 10).len(), 4);
        assert!(resample(&[], 4).is_empty());
        // Every point is covered even when the split is uneven.
        let uneven = resample(&points, 3);
        assert_eq!(uneven.iter().map(|p| p.errors).sum::<u32>(), 6);
    }

    #[test]
    fn nice_scale_produces_round_axis_maxima() {
        assert_eq!(nice_scale(0.0), 20.0);
        assert_eq!(nice_scale(20.0), 20.0);
        assert_eq!(nice_scale(21.0), 30.0);
        assert_eq!(nice_scale(59.0), 60.0);
        assert_eq!(nice_scale(61.0), 80.0);
        assert_eq!(nice_scale(104.0), 120.0);
        assert_eq!(nice_scale(161.0), 200.0);
        assert_eq!(nice_scale(f64::NAN), 20.0);
    }

    #[test]
    fn formatting_helpers_round_sensibly() {
        assert_eq!(format_accuracy(99.95), "100%");
        assert_eq!(format_accuracy(99.94), "99.9%");
        assert_eq!(format_accuracy(97.24), "97.2%");
        assert_eq!(format_accuracy(97.26), "97.3%");
        assert_eq!(format_consistency(99.5), "100%");
        assert_eq!(format_consistency(82.6), "83%");
        assert_eq!(format_seconds(30.0), "30s");
        assert_eq!(format_seconds(8.42), "8.4s");
        assert_eq!(format_seconds(120.04), "120s");
    }

    #[test]
    fn unimplemented_quote_mode_results_use_the_quote_descriptor() {
        let mut app = test_app(32);
        app.config.mode = Mode::Quote;
        app.config.quote_length = QuoteLength::Short;
        let mut test = crate::engine::TypingTest::new(
            app.config.settings(),
            crate::content::generate(
                &app.config.settings(),
                &mut crate::content::Rng::from_seed(3),
            ),
        );
        let now = std::time::Instant::now();
        let words = test.words.clone();
        for (i, word) in words.iter().enumerate() {
            for ch in word.chars() {
                test.type_char(ch, now);
            }
            if i + 1 < words.len() {
                test.press_space(now);
            }
        }
        assert!(test.finished());
        let result = test.take_result().unwrap();
        app.results = Some(ResultsView {
            result,
            is_personal_best: true,
            previous_best: None,
            tests_for_mode: 1,
        });
        app.screen = Screen::Results;
        let buf = render(&app, 64, 20);
        let text = all_text(&buf);
        assert!(text.contains("quote short"), "{text}");
    }
}
