//! The typing engine: input handling, timing and result metrics.

use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::content::{GeneratedTest, MAX_EXTRA_CHARS, Mode, Quote, TestSettings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyLog {
    /// Milliseconds since the first valid keypress.
    pub at_ms: u64,
    pub correct: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GraphPoint {
    pub wpm: f64,
    pub raw: f64,
    pub errors: u32,
}

#[derive(Clone, Debug)]
pub struct TestResult {
    pub descriptor: String,
    pub mode: Mode,
    pub wpm: f64,
    pub raw: f64,
    pub accuracy: f64,
    pub consistency: f64,
    pub duration_secs: f64,
    pub chars_correct: u32,
    pub chars_incorrect: u32,
    pub chars_extra: u32,
    pub chars_missed: u32,
    pub correct_keys: u32,
    pub incorrect_keys: u32,
    /// Expected target characters that were mistyped, most frequent first.
    pub weak_keys: Vec<(char, u32)>,
    pub quote: Option<Quote>,
    pub graph: Vec<GraphPoint>,
    pub finished_unix: u64,
}

impl TestResult {
    pub fn total_keys(&self) -> u32 {
        self.correct_keys + self.incorrect_keys
    }
}

pub struct TypingTest {
    pub settings: TestSettings,
    pub words: Vec<String>,
    /// Input for each word. Only the current word and earlier ones are non-empty.
    pub typed: Vec<String>,
    pub current: usize,
    quote: Option<Quote>,
    time_limit: Option<Duration>,
    started_at: Option<Instant>,
    finished: bool,
    log: Vec<KeyLog>,
    correct_keys: u32,
    incorrect_keys: u32,
    chars_correct: u32,
    chars_incorrect: u32,
    chars_extra: u32,
    weak_keys: BTreeMap<char, u32>,
    /// Set when the final timed word is committed with space, including the
    /// pool-exhausted case where `current` cannot advance any further.
    all_words_committed: bool,
    result: Option<TestResult>,
}

impl TypingTest {
    pub fn new(settings: TestSettings, generated: GeneratedTest) -> Self {
        let count = generated.words.len();
        let time_limit = if settings.mode == Mode::Time {
            Some(Duration::from_secs(settings.time_secs))
        } else {
            None
        };
        Self {
            settings,
            words: generated.words,
            typed: vec![String::new(); count],
            current: 0,
            quote: generated.quote,
            time_limit,
            started_at: None,
            finished: false,
            log: Vec::with_capacity(256),
            correct_keys: 0,
            incorrect_keys: 0,
            chars_correct: 0,
            chars_incorrect: 0,
            chars_extra: 0,
            weak_keys: BTreeMap::new(),
            all_words_committed: false,
            result: None,
        }
    }

    pub fn quote(&self) -> Option<Quote> {
        self.quote
    }

    pub fn time_limit(&self) -> Option<Duration> {
        self.time_limit
    }

    pub fn started(&self) -> bool {
        self.started_at.is_some()
    }

    pub fn finished(&self) -> bool {
        self.finished
    }

    pub fn result(&self) -> Option<&TestResult> {
        self.result.as_ref()
    }

    pub fn take_result(&mut self) -> Option<TestResult> {
        self.result.take()
    }

    pub fn current_input(&self) -> &str {
        self.typed
            .get(self.current)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// Time elapsed since the first valid key. Zero before the test starts.
    /// After a timed test finishes this reports the credited duration.
    pub fn elapsed(&self, now: Instant) -> Duration {
        if let Some(result) = &self.result {
            return Duration::from_secs_f64(result.duration_secs);
        }
        match self.started_at {
            Some(start) => now.saturating_duration_since(start),
            None => Duration::ZERO,
        }
    }

    /// Remaining time for a timed test. `None` for words and quote tests.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        let limit = self.time_limit?;
        Some(limit.saturating_sub(self.elapsed(now)))
    }

    /// Live net WPM. Suppressed for the first half second so the first
    /// keystrokes do not flash absurd numbers on screen.
    pub fn live_wpm(&self, now: Instant) -> f64 {
        if !self.started() {
            return 0.0;
        }
        let elapsed = self.elapsed(now).as_secs_f64();
        if elapsed < 0.5 {
            return 0.0;
        }
        self.correct_keys as f64 / 5.0 / (elapsed / 60.0)
    }

    pub fn live_accuracy(&self) -> f64 {
        let total = self.correct_keys + self.incorrect_keys;
        if total == 0 {
            100.0
        } else {
            self.correct_keys as f64 / total as f64 * 100.0
        }
    }

    pub fn is_running(&self) -> bool {
        self.started() && !self.finished()
    }

    fn is_time_up(&self, now: Instant) -> bool {
        match (self.time_limit, self.started_at) {
            (Some(limit), Some(start)) => now.saturating_duration_since(start) >= limit,
            _ => false,
        }
    }

    /// Advance the clock. Finishes a timed test when time runs out. Returns
    /// `true` if this call finished the test.
    pub fn update(&mut self, now: Instant) -> bool {
        if self.finished {
            return false;
        }
        if self.is_time_up(now) {
            self.finish(now);
            return true;
        }
        false
    }

    /// Handle a printable ASCII character. Non-ASCII input is ignored.
    pub fn type_char(&mut self, ch: char, now: Instant) {
        if self.finished || !ch.is_ascii_graphic() || self.current >= self.words.len() {
            return;
        }
        if self.is_time_up(now) {
            self.finish(now);
            return;
        }
        let start = *self.started_at.get_or_insert(now);
        let target_len = self.words[self.current].len();
        let pos = self.typed[self.current].len();
        if pos >= target_len + MAX_EXTRA_CHARS {
            return;
        }

        let expected = self.words[self.current].as_bytes().get(pos).copied();
        let correct = expected == Some(ch as u8);
        if correct {
            self.correct_keys += 1;
            self.chars_correct += 1;
        } else {
            self.incorrect_keys += 1;
            if pos >= target_len {
                self.chars_extra += 1;
            } else {
                self.chars_incorrect += 1;
            }
            if let Some(expected) = expected {
                *self.weak_keys.entry(expected as char).or_insert(0) += 1;
            }
        }
        self.log.push(KeyLog {
            at_ms: now.saturating_duration_since(start).as_millis() as u64,
            correct,
        });
        self.typed[self.current].push(ch);

        // In words and quote modes the test ends as soon as the final word is
        // completed exactly. A mistyped final word still needs a space to end.
        if self.settings.mode != Mode::Time
            && self.current + 1 == self.words.len()
            && self.typed[self.current] == self.words[self.current]
        {
            self.finish(now);
        }
    }

    /// Commit the current word. Empty input is ignored: pressing space at the
    /// start of a word does not skip it and does not count as a keystroke.
    pub fn press_space(&mut self, now: Instant) {
        if self.finished || self.current >= self.words.len() {
            return;
        }
        if self.is_time_up(now) {
            self.finish(now);
            return;
        }
        if self.typed[self.current].is_empty() {
            return;
        }
        let start = *self.started_at.get_or_insert(now);
        let correct = self.typed[self.current] == self.words[self.current];
        if correct {
            self.correct_keys += 1;
        } else {
            self.incorrect_keys += 1;
        }
        self.log.push(KeyLog {
            at_ms: now.saturating_duration_since(start).as_millis() as u64,
            correct,
        });

        if self.current + 1 >= self.words.len() {
            self.all_words_committed = true;
            self.finish(now);
        } else {
            self.current += 1;
        }
    }

    /// Delete the last typed character, stepping back to the previous word if
    /// the current word is empty. Keystroke statistics are never undone.
    pub fn backspace(&mut self, now: Instant) {
        if self.finished || self.current >= self.typed.len() {
            return;
        }
        if self.is_time_up(now) {
            self.finish(now);
            return;
        }
        if !self.typed[self.current].is_empty() {
            self.typed[self.current].pop();
        } else if self.current > 0 {
            self.current -= 1;
        }
    }

    /// Clear the current word's input in one go.
    pub fn clear_word(&mut self, now: Instant) {
        if self.finished || self.current >= self.typed.len() {
            return;
        }
        if self.is_time_up(now) {
            self.finish(now);
            return;
        }
        self.typed[self.current].clear();
    }

    fn finish(&mut self, now: Instant) {
        if self.finished {
            return;
        }
        self.finished = true;

        let raw_elapsed = match self.started_at {
            Some(start) => now.saturating_duration_since(start),
            None => Duration::ZERO,
        };
        let duration_secs = match self.settings.mode {
            Mode::Time => {
                let limit = self.time_limit.unwrap_or(raw_elapsed).as_secs_f64();
                // Normally the clock expires exactly at the limit. If the word
                // pool is ever exhausted early, credit only the time used.
                if raw_elapsed.as_secs_f64() + 1e-6 < limit {
                    raw_elapsed.as_secs_f64().max(0.001)
                } else {
                    limit
                }
            }
            Mode::Words | Mode::Quote | Mode::Custom => raw_elapsed.as_secs_f64().max(0.001),
        };

        let correct_keys = self.correct_keys;
        let incorrect_keys = self.incorrect_keys;
        let total_keys = correct_keys + incorrect_keys;
        let minutes = duration_secs / 60.0;
        let wpm = correct_keys as f64 / 5.0 / minutes;
        let raw = total_keys as f64 / 5.0 / minutes;
        let accuracy = if total_keys == 0 {
            100.0
        } else {
            correct_keys as f64 / total_keys as f64 * 100.0
        };

        let missed = self.missed_chars();
        let graph = self.build_graph(duration_secs);
        let consistency = self.consistency(duration_secs);
        let mut weak_keys: Vec<(char, u32)> =
            self.weak_keys.iter().map(|(&ch, &n)| (ch, n)).collect();
        weak_keys.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let finished_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        self.result = Some(TestResult {
            descriptor: self.settings.descriptor(),
            mode: self.settings.mode,
            wpm,
            raw,
            accuracy,
            consistency,
            duration_secs,
            chars_correct: self.chars_correct,
            chars_incorrect: self.chars_incorrect,
            chars_extra: self.chars_extra,
            chars_missed: missed,
            correct_keys,
            incorrect_keys,
            weak_keys,
            quote: self.quote,
            graph,
            finished_unix,
        });
    }

    /// Target characters that were never filled by a keystroke.
    fn missed_chars(&self) -> u32 {
        let mut missed = 0u32;
        if self.words.is_empty() {
            return 0;
        }
        let last = match self.settings.mode {
            Mode::Time => {
                // Only words the user actually committed (space) count as missed.
                // The current in-progress word is not penalized when time runs out.
                if self.all_words_committed {
                    self.words.len() - 1
                } else if self.current == 0 {
                    return 0;
                } else {
                    self.current - 1
                }
            }
            Mode::Words | Mode::Quote | Mode::Custom => self.words.len() - 1,
        };
        for i in 0..=last {
            let target_len = self.words[i].len();
            let typed_len = self.typed[i].len().min(target_len);
            missed += (target_len - typed_len) as u32;
        }
        missed
    }

    /// Raw WPM of every one-second window, expanding the final partial window
    /// to a full-second rate. Consistency is `100 * (1 - stddev / mean)`.
    fn consistency(&self, duration_secs: f64) -> f64 {
        if self.log.is_empty() || duration_secs <= 0.0 {
            return 0.0;
        }
        let windows = ((duration_secs - 1e-9).ceil() as usize).max(1);
        let mut counts = vec![0u32; windows];
        for entry in &self.log {
            let bucket = ((entry.at_ms as f64 / 1000.0).floor() as usize).min(windows - 1);
            counts[bucket] += 1;
        }
        let mut rates = Vec::with_capacity(windows);
        for (i, count) in counts.iter().enumerate() {
            let width = if i + 1 == windows {
                (duration_secs - i as f64).max(0.001)
            } else {
                1.0
            };
            rates.push(*count as f64 / 5.0 / (width / 60.0));
        }
        let mean = rates.iter().sum::<f64>() / rates.len() as f64;
        if mean <= 0.0 {
            return 0.0;
        }
        let variance = rates.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / rates.len() as f64;
        let stddev = variance.sqrt();
        (100.0 * (1.0 - stddev / mean)).clamp(0.0, 100.0)
    }

    /// Evenly spaced WPM / raw / error samples for the result chart.
    fn build_graph(&self, duration_secs: f64) -> Vec<GraphPoint> {
        let samples = ((duration_secs * 2.0).ceil() as usize).clamp(2, 60);
        let bucket_secs = duration_secs / samples as f64;
        let mut correct = vec![0u32; samples];
        let mut total = vec![0u32; samples];
        let mut errors = vec![0u32; samples];
        for entry in &self.log {
            let t = entry.at_ms as f64 / 1000.0;
            let idx = ((t / bucket_secs).floor() as usize).min(samples - 1);
            total[idx] += 1;
            if entry.correct {
                correct[idx] += 1;
            } else {
                errors[idx] += 1;
            }
        }
        let minutes = bucket_secs / 60.0;
        (0..samples)
            .map(|i| GraphPoint {
                wpm: correct[i] as f64 / 5.0 / minutes,
                raw: total[i] as f64 / 5.0 / minutes,
                errors: errors[i],
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{GeneratedTest, Quote, TestSettings};
    use std::thread::sleep;

    fn settings(mode: Mode, word_count: usize, time_secs: u64) -> TestSettings {
        TestSettings {
            mode,
            time_secs,
            word_count,
            quote_length: crate::content::QuoteLength::Short,
            punctuation: false,
            numbers: false,
        }
    }

    fn test_with(words: &[&str], mode: Mode, time_secs: u64) -> TypingTest {
        let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        TypingTest::new(
            settings(mode, words.len(), time_secs),
            GeneratedTest { words, quote: None },
        )
    }

    #[test]
    fn perfect_single_word_finishes_automatically() {
        let t0 = Instant::now();
        let mut test = test_with(&["hello"], Mode::Words, 30);
        for (i, ch) in "hello".chars().enumerate() {
            test.type_char(ch, t0 + Duration::from_secs(i as u64));
        }
        assert!(test.finished());
        let result = test.result().unwrap();
        assert_eq!(result.correct_keys, 5);
        assert_eq!(result.incorrect_keys, 0);
        assert!((result.accuracy - 100.0).abs() < 1e-9);
        assert!((result.duration_secs - 4.0).abs() < 1e-9);
        // 1 word in 4 seconds => 1 / (4 / 60) = 15 wpm.
        assert!((result.wpm - 15.0).abs() < 1e-9);
        assert!((result.raw - 15.0).abs() < 1e-9);
        assert_eq!(result.chars_correct, 5);
        assert_eq!(result.chars_missed, 0);
        assert_eq!(result.chars_extra, 0);
        assert_eq!(result.chars_incorrect, 0);
    }

    #[test]
    fn mistakes_corrections_and_spaces_are_counted_honestly() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Words, 30);
        test.type_char('a', t0); // correct
        test.type_char('x', t0); // incorrect
        test.backspace(t0);
        test.type_char('b', t0 + Duration::from_secs(5)); // correct
        test.press_space(t0 + Duration::from_secs(5)); // correct: word matches
        test.type_char('c', t0 + Duration::from_secs(8)); // correct
        test.type_char('d', t0 + Duration::from_secs(10)); // correct, finishes
        assert!(test.finished());
        let r = test.result().unwrap();
        assert_eq!(r.correct_keys, 5);
        assert_eq!(r.incorrect_keys, 1);
        assert_eq!(r.chars_correct, 4);
        assert_eq!(r.chars_incorrect, 1);
        assert_eq!(r.chars_extra, 0);
        assert_eq!(r.chars_missed, 0);
        assert!((r.duration_secs - 10.0).abs() < 1e-9);
        assert!((r.wpm - 6.0).abs() < 1e-9);
        assert!((r.raw - 7.2).abs() < 1e-9);
        assert!((r.accuracy - 500.0 / 6.0).abs() < 1e-9);
    }

    #[test]
    fn skipped_and_extra_characters_are_reported() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Words, 30);
        test.type_char('a', t0);
        test.type_char('b', t0);
        test.type_char('x', t0); // extra
        test.press_space(t0 + Duration::from_secs(2)); // wrong: word mismatched
        test.type_char('c', t0 + Duration::from_secs(2));
        test.type_char('d', t0 + Duration::from_secs(2));
        assert!(test.finished());
        let r = test.result().unwrap();
        assert_eq!(r.chars_correct, 4);
        assert_eq!(r.chars_extra, 1);
        assert_eq!(r.chars_missed, 0);
        assert_eq!(r.correct_keys, 4);
        assert_eq!(r.incorrect_keys, 2);

        let mut test = test_with(&["hello", "world"], Mode::Words, 30);
        test.type_char('h', t0);
        test.type_char('e', t0);
        test.type_char('l', t0);
        test.press_space(t0 + Duration::from_secs(1));
        for ch in "world".chars() {
            test.type_char(ch, t0 + Duration::from_secs(2));
        }
        assert!(test.finished());
        let r = test.result().unwrap();
        assert_eq!(r.chars_correct, 8);
        assert_eq!(r.chars_missed, 2);
        assert_eq!(r.correct_keys, 8);
        assert_eq!(r.incorrect_keys, 1);
        assert!((r.accuracy - 800.0 / 9.0).abs() < 1e-9);
    }

    #[test]
    fn empty_space_and_early_backspace_are_ignored() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Words, 30);
        test.press_space(t0);
        test.backspace(t0);
        test.clear_word(t0);
        assert!(!test.started());
        assert_eq!(test.current, 0);
        assert_eq!(test.correct_keys, 0);
        assert_eq!(test.incorrect_keys, 0);
        assert!(!test.finished());
    }

    #[test]
    fn backspace_steps_back_to_the_previous_word() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Words, 30);
        test.type_char('a', t0);
        test.type_char('b', t0);
        test.press_space(t0);
        assert_eq!(test.current, 1);
        test.backspace(t0);
        assert_eq!(test.current, 0);
        assert_eq!(test.typed[0], "ab");
        test.clear_word(t0);
        assert_eq!(test.typed[0], "");
    }

    #[test]
    fn last_word_must_be_exact_or_committed_with_space() {
        let t0 = Instant::now();
        let mut test = test_with(&["go"], Mode::Words, 30);
        test.type_char('n', t0);
        test.type_char('o', t0);
        assert!(!test.finished());
        test.press_space(t0 + Duration::from_secs(3));
        assert!(test.finished());
        let r = test.result().unwrap();
        // 'n' is wrong, 'o' matches the second letter, and space is wrong.
        assert_eq!(r.chars_incorrect, 1);
        assert_eq!(r.chars_correct, 1);
        assert_eq!(r.chars_missed, 0);
        assert_eq!(r.correct_keys, 1);
        assert_eq!(r.incorrect_keys, 2);
    }

    #[test]
    fn timed_test_starts_on_first_key_and_ends_at_limit() {
        let t0 = Instant::now();
        let mut test = test_with(&["abcde", "fghij", "klmno"], Mode::Time, 30);
        assert!(!test.update(t0 + Duration::from_secs(1)));
        test.type_char('a', t0);
        test.type_char('b', t0 + Duration::from_secs(1));
        test.type_char('c', t0 + Duration::from_secs(2));
        // Wrong key: timer already running.
        assert!(!test.update(t0 + Duration::from_secs(29)));
        assert!(!test.finished());
        assert!(test.update(t0 + Duration::from_secs(30)));
        assert!(test.finished());
        assert!(!test.update(t0 + Duration::from_secs(31)));
        let r = test.result().unwrap();
        assert_eq!(r.descriptor, "time 30");
        assert!((r.duration_secs - 30.0).abs() < 1e-9);
        assert_eq!(r.correct_keys, 3);
        assert!((r.wpm - 1.2).abs() < 1e-9);
        // Current word was never committed; timed mode does not penalize its tail.
        assert_eq!(r.chars_missed, 0);
        // Input after finishing is ignored.
        test.type_char('z', t0 + Duration::from_secs(33));
        assert_eq!(test.result().unwrap().correct_keys, 3);
    }

    #[test]
    fn timed_test_space_commits_and_counts_missed_words() {
        let t0 = Instant::now();
        let mut test = test_with(&["abcde", "fghij", "klmno"], Mode::Time, 15);
        test.type_char('a', t0);
        test.press_space(t0 + Duration::from_secs(1));
        test.type_char('f', t0 + Duration::from_secs(2));
        assert!(test.update(t0 + Duration::from_secs(15)));
        let r = test.result().unwrap();
        assert_eq!(r.descriptor, "time 15");
        assert_eq!(r.correct_keys, 2);
        assert_eq!(r.incorrect_keys, 1);
        // "bcde" missed in committed word 0. Word 1 was in-progress at timeout,
        // so its untyped tail is not penalized.
        assert_eq!(r.chars_missed, 4);
        assert_eq!(r.chars_incorrect, 0);
    }

    #[test]
    fn extra_characters_are_capped() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Words, 30);
        test.type_char('a', t0);
        test.type_char('b', t0);
        for _ in 0..(MAX_EXTRA_CHARS + 5) {
            test.type_char('z', t0);
        }
        let r_len = test.typed[0].len();
        assert_eq!(r_len, 2 + MAX_EXTRA_CHARS);
        assert_eq!(test.incorrect_keys as usize, MAX_EXTRA_CHARS);
    }

    #[test]
    fn non_ascii_characters_are_ignored() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab"], Mode::Words, 30);
        test.type_char('é', t0);
        test.type_char('\t', t0);
        assert!(!test.started());
        assert_eq!(test.typed[0], "");
    }

    #[test]
    fn consistency_is_perfect_for_steady_typing() {
        let t0 = Instant::now();
        let mut test = test_with(&["a", "b", "c", "d", "ef"], Mode::Words, 30);
        // Five keystrokes in each one-second window. The final key lands at 2s
        // and closes the test.
        for (ch, secs) in [('a', 0.0), (' ', 0.2), ('b', 0.3), (' ', 0.4), ('c', 0.5)] {
            if ch == ' ' {
                test.press_space(t0 + Duration::from_secs_f64(secs));
            } else {
                test.type_char(ch, t0 + Duration::from_secs_f64(secs));
            }
        }
        for (ch, secs) in [(' ', 1.1), ('d', 1.2), (' ', 1.3), ('e', 1.4)] {
            if ch == ' ' {
                test.press_space(t0 + Duration::from_secs_f64(secs));
            } else {
                test.type_char(ch, t0 + Duration::from_secs_f64(secs));
            }
        }
        test.type_char('f', t0 + Duration::from_secs(2));
        assert!(test.finished());
        let r = test.result().unwrap();
        assert!((r.duration_secs - 2.0).abs() < 1e-9);
        assert!((r.consistency - 100.0).abs() < 1e-9, "{}", r.consistency);
    }

    #[test]
    fn consistency_drops_when_pace_is_uneven() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Words, 30);
        for _ in 0..4 {
            test.type_char('a', t0); // wrong burst in the first instant
            test.backspace(t0);
        }
        test.type_char('a', t0);
        test.type_char('b', t0 + Duration::from_secs(2));
        test.press_space(t0 + Duration::from_secs(4));
        test.type_char('c', t0 + Duration::from_secs(7));
        test.type_char('d', t0 + Duration::from_secs(10));
        let r = test.result().unwrap();
        assert!(r.consistency < 50.0, "{}", r.consistency);
        assert!(r.consistency >= 0.0);
    }

    #[test]
    fn graph_is_bounded_and_non_empty() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Words, 30);
        test.type_char('a', t0);
        test.type_char('b', t0 + Duration::from_secs(1));
        test.press_space(t0 + Duration::from_secs(1));
        test.type_char('c', t0 + Duration::from_secs(2));
        test.type_char('d', t0 + Duration::from_secs(2));
        let r = test.result().unwrap();
        assert!((2..=60).contains(&r.graph.len()));
        assert!(r.graph.iter().any(|p| p.wpm > 0.0));
    }

    #[test]
    fn quote_mode_finishes_on_final_character() {
        let t0 = Instant::now();
        let words: Vec<String> = "stay hungry".split(' ').map(str::to_owned).collect();
        let quote = Quote {
            text: "stay hungry",
            author: "Test",
        };
        let mut test = TypingTest::new(
            settings(Mode::Quote, 0, 30),
            GeneratedTest {
                words,
                quote: Some(quote),
            },
        );
        for ch in "stay".chars() {
            test.type_char(ch, t0);
        }
        test.press_space(t0);
        assert_eq!(test.current, 1);
        for ch in "hungry".chars() {
            test.type_char(ch, t0 + Duration::from_secs(1));
        }
        assert!(test.finished());
        assert_eq!(test.result().unwrap().quote.unwrap().author, "Test");
    }

    #[test]
    fn live_stats_wait_half_a_second() {
        let t0 = Instant::now();
        let mut test = test_with(&["abc"], Mode::Time, 30);
        test.type_char('a', t0);
        assert_eq!(test.live_wpm(t0), 0.0);
        let later = t0 + Duration::from_secs(6);
        // 1 correct key in 6s = 2 wpm.
        assert!((test.live_wpm(later) - 2.0).abs() < 1e-9);
        assert!((test.live_accuracy() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn typing_after_time_limit_is_ignored() {
        let t0 = Instant::now();
        let mut test = test_with(&["hello", "world"], Mode::Time, 5);
        test.type_char('h', t0);
        assert!(!test.finished());
        test.type_char('e', t0 + Duration::from_secs(6));
        let result = test.result().unwrap();
        assert_eq!(result.correct_keys, 1);
        assert_eq!(result.incorrect_keys, 0);
    }

    #[test]
    fn timed_missed_chars_count_previous_word_after_space() {
        let t0 = Instant::now();
        let mut test = test_with(&["hello", "world", "again"], Mode::Time, 15);
        // Type "hel" + space: commits wrong word, moves to "world" (empty), then timer ends.
        for (i, ch) in "hel".chars().enumerate() {
            test.type_char(ch, t0 + Duration::from_secs(i as u64));
        }
        test.press_space(t0 + Duration::from_secs(3));
        assert_eq!(test.current, 1);
        assert!(test.typed[1].is_empty());
        assert!(test.update(t0 + Duration::from_secs(15)));
        let result = test.result().unwrap();
        // "hello" missed "lo" (2 chars). "world"/"again" were never attempted in timed mode.
        assert_eq!(result.chars_missed, 2);
        assert_eq!(result.chars_correct, 3);
    }

    #[test]
    fn results_are_available_once() {
        let t0 = Instant::now();
        let mut test = test_with(&["hi"], Mode::Words, 30);
        test.type_char('h', t0);
        test.type_char('i', t0);
        assert!(test.result().is_some());
        let taken = test.take_result().unwrap();
        assert_eq!(taken.descriptor, "words 1");
        assert!(test.result().is_none());
        sleep(Duration::from_millis(1));
    }

    #[test]
    fn weak_keys_count_mistyped_target_characters_only() {
        let t0 = Instant::now();
        let mut test = test_with(&["abc"], Mode::Words, 30);
        test.type_char('a', t0); // correct
        test.type_char('x', t0); // target was 'b'
        test.backspace(t0);
        test.type_char('y', t0); // target was 'b' again
        test.backspace(t0);
        test.type_char('b', t0);
        test.type_char('z', t0); // target was 'c'
        test.backspace(t0);
        test.type_char('c', t0); // finishes
        assert!(test.finished());
        let r = test.result().unwrap();
        assert_eq!(r.weak_keys, vec![('b', 2), ('c', 1)]);
        assert_eq!(r.correct_keys, 3);
        assert_eq!(r.incorrect_keys, 3);
    }

    #[test]
    fn backspace_retype_still_counts_both_keystrokes() {
        // Documented semantics: correcting with backspace does not erase the
        // earlier mistake from raw WPM or accuracy.
        let t0 = Instant::now();
        let mut test = test_with(&["ab"], Mode::Words, 30);
        test.type_char('a', t0);
        test.type_char('x', t0);
        test.backspace(t0);
        test.type_char('b', t0 + Duration::from_secs(6));
        assert!(test.finished());
        let r = test.result().unwrap();
        assert_eq!(r.chars_correct, 2);
        assert_eq!(r.chars_incorrect, 1);
        assert_eq!(r.correct_keys, 2);
        assert_eq!(r.incorrect_keys, 1);
        // 2 correct keys in 6s -> 4 WPM; raw includes the corrected mistake.
        assert!((r.wpm - 4.0).abs() < 1e-9);
        assert!((r.raw - 6.0).abs() < 1e-9);
        assert!((r.accuracy - 200.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn timed_pool_exhaustion_counts_last_committed_word_as_missed() {
        let t0 = Instant::now();
        let mut test = test_with(&["ab", "cd"], Mode::Time, 15);
        test.type_char('a', t0);
        test.press_space(t0 + Duration::from_secs(1)); // commits "ab" as "a"
        assert_eq!(test.current, 1);
        test.type_char('c', t0 + Duration::from_secs(2));
        test.press_space(t0 + Duration::from_secs(3)); // commits final "cd" as "c"
        assert!(test.finished());
        let r = test.result().unwrap();
        // "ab": 1 missed, "cd": 1 missed. The last committed word must count.
        assert_eq!(r.chars_missed, 2);
        assert!((r.duration_secs - 3.0).abs() < 1e-9);
        assert_eq!(r.weak_keys, vec![]);
    }
}
