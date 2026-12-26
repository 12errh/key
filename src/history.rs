//! Persistent test history, stored as an append-only TSV file.
//!
//! Columns: timestamp, descriptor, wpm, raw, accuracy, consistency, duration,
//! chars_correct, chars_incorrect, chars_extra, chars_missed.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use crate::engine::TestResult;

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub timestamp: u64,
    pub descriptor: String,
    pub wpm: f64,
    pub raw: f64,
    pub accuracy: f64,
    pub consistency: f64,
    pub duration_secs: f64,
    pub chars_correct: u32,
    pub chars_incorrect: u32,
    pub chars_extra: u32,
    pub chars_missed: u32,
}

impl Record {
    pub fn from_result(result: &TestResult) -> Self {
        Self {
            timestamp: result.finished_unix,
            descriptor: result.descriptor.clone(),
            wpm: result.wpm,
            raw: result.raw,
            accuracy: result.accuracy,
            consistency: result.consistency,
            duration_secs: result.duration_secs,
            chars_correct: result.chars_correct,
            chars_incorrect: result.chars_incorrect,
            chars_extra: result.chars_extra,
            chars_missed: result.chars_missed,
        }
    }

    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}",
            self.timestamp,
            self.descriptor,
            self.wpm,
            self.raw,
            self.accuracy,
            self.consistency,
            self.duration_secs,
            self.chars_correct,
            self.chars_incorrect,
            self.chars_extra,
            self.chars_missed
        )
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let parts: Vec<&str> = line.trim_end_matches(['\r', '\n']).split('\t').collect();
        if parts.len() != 11 {
            return None;
        }
        let timestamp = parts[0].parse::<u64>().ok()?;
        let descriptor = parts[1].trim();
        if descriptor.is_empty() {
            return None;
        }
        let finite = |s: &str| -> Option<f64> {
            let value = s.parse::<f64>().ok()?;
            (value.is_finite() && value >= 0.0).then_some(value)
        };
        Some(Self {
            timestamp,
            descriptor: descriptor.to_owned(),
            wpm: finite(parts[2])?,
            raw: finite(parts[3])?,
            accuracy: finite(parts[4])?,
            consistency: finite(parts[5])?,
            duration_secs: finite(parts[6])?,
            chars_correct: parts[7].parse().ok()?,
            chars_incorrect: parts[8].parse().ok()?,
            chars_extra: parts[9].parse().ok()?,
            chars_missed: parts[10].parse().ok()?,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct History {
    records: Vec<Record>,
}

impl History {
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::default(),
        }
    }

    pub fn parse(text: &str) -> Self {
        Self {
            records: text.lines().filter_map(Record::from_line).collect(),
        }
    }

    pub fn push(&mut self, record: Record) {
        self.records.push(record);
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn total(&self) -> usize {
        self.records.len()
    }

    pub fn count(&self, descriptor: &str) -> usize {
        self.records
            .iter()
            .filter(|r| r.descriptor == descriptor)
            .count()
    }

    /// Highest net WPM for a descriptor, or `None` if it has never been played.
    pub fn best(&self, descriptor: &str) -> Option<f64> {
        self.records
            .iter()
            .filter(|r| r.descriptor == descriptor)
            .map(|r| r.wpm)
            .fold(None, |best, wpm| match best {
                Some(current) if current >= wpm => Some(current),
                _ => Some(wpm),
            })
    }

    /// Append a record to the TSV file, creating parent directories and the
    /// file itself if needed.
    pub fn append_to(path: &Path, record: &Record) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        writeln!(file, "{}", record.to_line())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample(descriptor: &str, wpm: f64) -> Record {
        Record {
            timestamp: 1_700_000_000,
            descriptor: descriptor.to_owned(),
            wpm,
            raw: wpm + 5.5,
            accuracy: 96.25,
            consistency: 81.5,
            duration_secs: 30.0,
            chars_correct: 140,
            chars_incorrect: 3,
            chars_extra: 1,
            chars_missed: 2,
        }
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir().join(format!(
            "key-history-test-{}-{}-{}",
            tag,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn record_line_round_trip() {
        let record = sample("time 30", 84.125);
        let line = record.to_line();
        assert_eq!(line.split('\t').count(), 11);
        let parsed = Record::from_line(&line).unwrap();
        assert_eq!(parsed.timestamp, record.timestamp);
        assert_eq!(parsed.descriptor, "time 30");
        assert!((parsed.wpm - 84.125).abs() < 1e-9);
        assert!((parsed.accuracy - 96.25).abs() < 1e-9);
        assert_eq!(parsed.chars_correct, 140);
        assert_eq!(parsed.chars_extra, 1);
    }

    #[test]
    fn malformed_lines_are_skipped() {
        let mut text = String::new();
        text.push_str(&sample("time 30", 60.0).to_line());
        text.push('\n');
        text.push_str("garbage\n");
        text.push_str("1\twords 10\tNaN\t1\t1\t1\t1\t1\t1\t1\t1\n");
        text.push_str("1\twords 10\t-5\t1\t1\t1\t1\t1\t1\t1\t1\n");
        text.push_str("1\t\t10\t1\t1\t1\t1\t1\t1\t1\t1\n");
        text.push_str(&sample("words 25", 70.0).to_line());
        text.push_str("\r\n");
        let history = History::parse(&text);
        assert_eq!(history.total(), 2);
        assert_eq!(history.best("time 30"), Some(60.0));
        assert_eq!(history.best("words 25"), Some(70.0));
    }

    #[test]
    fn best_and_count_are_scoped_by_descriptor() {
        let mut history = History::default();
        history.push(sample("time 30", 50.0));
        history.push(sample("time 30", 72.5));
        history.push(sample("time 30", 61.0));
        history.push(sample("words 25", 99.0));
        assert_eq!(history.total(), 4);
        assert_eq!(history.count("time 30"), 3);
        assert_eq!(history.count("quote short"), 0);
        assert_eq!(history.best("time 30"), Some(72.5));
        assert_eq!(history.best("words 25"), Some(99.0));
        assert_eq!(history.best("time 15"), None);
    }

    #[test]
    fn append_and_load_preserve_records() {
        let dir = temp_dir("append");
        let path = dir.join("nested").join("history.tsv");
        let a = sample("time 30", 50.0);
        let b = sample("time 30", 61.25);
        History::append_to(&path, &a).unwrap();
        History::append_to(&path, &b).unwrap();
        let loaded = History::load(&path);
        assert_eq!(loaded.total(), 2);
        assert_eq!(loaded.best("time 30"), Some(61.25));
        assert_eq!(loaded.count("time 30"), 2);
        // Loading twice reads the same records; appends are not duplicated.
        // (A fresh load is independent of in-memory state.)
        let again = History::load(&path);
        assert_eq!(again.total(), 2);
        let missing = History::load(&dir.join("nope.tsv"));
        assert_eq!(missing.total(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }
}
