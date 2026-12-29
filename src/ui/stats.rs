//! Aggregate statistics screen backed by the local test history.

use ratatui::style::{Modifier, Style};

use crate::app::App;
use crate::history::Record;

use super::{Painter, draw_hints, draw_note, span_width};

pub(crate) fn draw(p: &mut Painter, app: &App) {
    let footer_y = p.footer_top();
    draw_hints(
        p,
        footer_y,
        &[
            ("esc", "home"),
            ("tab / enter", "next test"),
            ("^T", "theme"),
            ("^C", "quit"),
        ],
    );
    draw_note(p, footer_y + 1, "progress from your local history");

    let theme = p.theme;
    let history = &app.history;
    let total = history.total();
    let mut y = p.body_top();
    let bottom = p.body_bottom();

    let heading_style = Style::new().fg(theme.text).add_modifier(Modifier::BOLD);
    let label_style = Style::new().fg(theme.accent).add_modifier(Modifier::BOLD);
    let muted_style = Style::new().fg(theme.muted);
    let text_style = Style::new().fg(theme.text);
    let value_style = Style::new().fg(theme.accent).add_modifier(Modifier::BOLD);

    let count_text = match total {
        0 => "no runs yet".to_owned(),
        1 => "1 run".to_owned(),
        n => format!("{n} runs"),
    };
    let count_w = span_width(&count_text);
    let _ = p.put_left(y, "stats", heading_style);
    if count_w < p.w {
        p.put_right(y, &count_text, muted_style);
    }
    y += 1;

    if total == 0 {
        p.put_left(
            y,
            "nothing recorded yet — finish a test to see your progress here",
            muted_style,
        );
        return;
    }

    let avg_wpm = history.average_wpm().unwrap_or(0.0);
    let avg_acc = history.average_accuracy().unwrap_or(0.0);
    let best = history.best_overall().unwrap_or(0.0);
    let summary = format!("avg {avg_wpm:.0} wpm  ·  avg acc {avg_acc:.0}%  ·  best {best:.0} wpm");
    p.put_left(y, &summary, text_style);
    y += 2;

    if y >= bottom {
        return;
    }
    p.put_left(y, "personal bests", label_style);
    y += 1;
    let bests = history.personal_bests();
    let mut shown = 0usize;
    for (descriptor, wpm) in bests.iter().rev().take(4) {
        if y >= bottom {
            return;
        }
        let runs = history.count(descriptor);
        let runs_text = if runs == 1 {
            "1 run".to_owned()
        } else {
            format!("{runs} runs")
        };
        let right = format!("{wpm:.0} wpm  ·  {runs_text}");
        let _ = p.put_left(y, descriptor, text_style);
        p.put_right(y, &right, value_style);
        y += 1;
        shown += 1;
    }
    if bests.len() > shown && y < bottom {
        let more = format!("+{} more modes", bests.len() - shown);
        p.put_left(y, &more, muted_style);
        y += 1;
    }

    y += 1;
    if y >= bottom {
        return;
    }
    p.put_left(y, "weak keys", label_style);
    y += 1;
    if y >= bottom {
        return;
    }
    let weak = history.weak_keys(8);
    if weak.is_empty() {
        p.put_left(y, "no mistyped keys recorded yet", muted_style);
    } else {
        let text = weak
            .iter()
            .map(|(ch, count)| format!("{ch}×{count}"))
            .collect::<Vec<_>>()
            .join("  ");
        p.put_left(y, &text, text_style);
    }
    y += 2;

    if y >= bottom {
        return;
    }
    p.put_left(y, "recent", label_style);
    y += 1;
    for record in history.recent(3) {
        if y >= bottom {
            break;
        }
        let left = format!(
            "{}  {:.0} wpm  {:.0}%",
            record.descriptor, record.wpm, record.accuracy
        );
        let age = format_age(record);
        let _ = p.put_left(y, &left, text_style);
        p.put_right(y, &age, muted_style);
        y += 1;
    }
}

fn format_age(record: &Record) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let age = now.saturating_sub(record.timestamp);
    match age {
        0..=59 => "just now".to_owned(),
        60..=3599 => format!("{}m ago", age / 60),
        3600..=86_399 => format!("{}h ago", age / 3600),
        _ => format!("{}d ago", age / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{render, row_text, test_app};
    use super::*;
    use crate::app::Screen;
    use ratatui::buffer::Buffer;

    fn all_text(buf: &Buffer) -> String {
        (0..buf.area.height)
            .map(|y| row_text(buf, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn record(timestamp: u64, descriptor: &str, wpm: f64, weak: Vec<(char, u32)>) -> Record {
        Record {
            timestamp,
            descriptor: descriptor.to_owned(),
            wpm,
            raw: wpm + 4.0,
            accuracy: 96.0,
            consistency: 80.0,
            duration_secs: 30.0,
            chars_correct: 100,
            chars_incorrect: 2,
            chars_extra: 1,
            chars_missed: 1,
            weak_keys: weak,
        }
    }

    #[test]
    fn stats_screen_summarizes_history_within_the_minimum_terminal() {
        let mut app = test_app(41);
        app.screen = Screen::Stats;
        app.history.push(record(1, "time 30", 60.0, vec![('e', 2)]));
        app.history
            .push(record(2, "words 25", 80.0, vec![('e', 1), ('r', 3)]));
        let buf = render(&app, 60, 20);
        let text = all_text(&buf);
        for needle in [
            "stats",
            "2 runs",
            "avg 70 wpm",
            "avg acc 96%",
            "best 80 wpm",
            "personal bests",
            "words 25",
            "time 30",
            "weak keys",
            "e×3",
            "r×3",
            "recent",
            "esc",
        ] {
            assert!(text.contains(needle), "missing {needle:?}\n{text}");
        }
        assert!(!text.contains("terminal too small"));
    }

    #[test]
    fn empty_stats_screen_explains_what_to_do() {
        let mut app = test_app(42);
        app.screen = Screen::Stats;
        let buf = render(&app, 60, 20);
        let text = all_text(&buf);
        assert!(text.contains("no runs yet"), "{text}");
        assert!(text.contains("finish a test"), "{text}");
    }
}
