//! Persistent test history, stored as a TSV file.
//!
//! Columns: timestamp, descriptor, wpm, raw, accuracy, consistency, duration,
//! chars_correct, chars_incorrect, chars_extra, chars_missed, weak_keys.
//! The twelfth column (hex-encoded mistyped target character counts) is
//! optional so 11-column files from older versions still load.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::engine::TestResult;

/// Maximum number of records kept on disk; older lines are rotated out.
pub const MAX_HISTORY_RECORDS: usize = 5000;
const LOCK_WAIT: Duration = Duration::from_millis(500);
const LOCK_STALE_AFTER: Duration = Duration::from_secs(10);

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
    /// Mistyped target characters, most frequent first.
    pub weak_keys: Vec<(char, u32)>,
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
            weak_keys: result.weak_keys.clone(),
        }
    }

    pub fn to_line(&self) -> String {
        let weak = self
            .weak_keys
            .iter()
            .map(|(ch, count)| format!("{:x}:{count}", *ch as u32))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{}\t{}",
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
            self.chars_missed,
            weak
        )
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let parts: Vec<&str> = line.trim_end_matches(['\r', '\n']).split('\t').collect();
        if parts.len() != 11 && parts.len() != 12 {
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
        let weak_keys = parts
            .get(11)
            .map(|field| parse_weak_keys(field))
            .unwrap_or_default();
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
            weak_keys,
        })
    }
}

fn parse_weak_keys(field: &str) -> Vec<(char, u32)> {
    let mut keys = Vec::new();
    for entry in field.split(',').filter(|entry| !entry.is_empty()) {
        let Some((code, count)) = entry.split_once(':') else {
            continue;
        };
        let Ok(code) = u32::from_str_radix(code, 16) else {
            continue;
        };
        let Ok(count) = count.parse::<u32>() else {
            continue;
        };
        let Some(ch) = char::from_u32(code) else {
            continue;
        };
        if count > 0 && !ch.is_whitespace() && !ch.is_control() {
            keys.push((ch, count));
        }
    }
    keys.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    keys
}

#[derive(Clone, Debug, Default)]
pub struct History {
    records: Vec<Record>,
}

impl History {
    pub fn load(path: &Path) -> Self {
        Self::load_checked(path).0
    }

    /// Load history, reporting read errors other than a missing file.
    pub fn load_checked(path: &Path) -> (Self, Option<String>) {
        match fs::read_to_string(path) {
            Ok(text) => (Self::parse(&text), None),
            Err(err) if err.kind() == io::ErrorKind::NotFound => (Self::default(), None),
            Err(err) => (
                Self::default(),
                Some(format!("could not read history {}: {err}", path.display())),
            ),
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

    pub fn average_wpm(&self) -> Option<f64> {
        self.average(|record| record.wpm)
    }

    pub fn average_accuracy(&self) -> Option<f64> {
        self.average(|record| record.accuracy)
    }

    fn average(&self, value: impl Fn(&Record) -> f64) -> Option<f64> {
        if self.records.is_empty() {
            return None;
        }
        Some(self.records.iter().map(value).sum::<f64>() / self.records.len() as f64)
    }

    pub fn best_overall(&self) -> Option<f64> {
        self.records
            .iter()
            .map(|record| record.wpm)
            .fold(None, |best, wpm| match best {
                Some(current) if current >= wpm => Some(current),
                _ => Some(wpm),
            })
    }

    /// Best net WPM per descriptor, sorted by descriptor for stable display.
    pub fn personal_bests(&self) -> Vec<(String, f64)> {
        let mut bests: BTreeMap<String, f64> = BTreeMap::new();
        for record in &self.records {
            let entry = bests.entry(record.descriptor.clone()).or_insert(record.wpm);
            if record.wpm > *entry {
                *entry = record.wpm;
            }
        }
        bests.into_iter().collect()
    }

    /// Most recent records first, up to `limit`.
    pub fn recent(&self, limit: usize) -> Vec<&Record> {
        self.records.iter().rev().take(limit).collect()
    }

    /// WPM series for the last `limit` runs, oldest first (for trend charts).
    pub fn wpm_trend(&self, limit: usize) -> Vec<f64> {
        let start = self.records.len().saturating_sub(limit);
        self.records[start..].iter().map(|r| r.wpm).collect()
    }

    /// Aggregate mistyped target characters across all runs, worst first.
    pub fn weak_keys(&self, limit: usize) -> Vec<(char, u32)> {
        let mut totals: BTreeMap<char, u32> = BTreeMap::new();
        for record in &self.records {
            for &(ch, count) in &record.weak_keys {
                *totals.entry(ch).or_insert(0) += count;
            }
        }
        let mut keys: Vec<(char, u32)> = totals.into_iter().collect();
        keys.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        keys.truncate(limit);
        keys
    }

    /// Append a record to the TSV file, creating parent directories and the
    /// file itself if needed. A short-lived lock file serializes concurrent
    /// writers, and the file is rotated to at most `MAX_HISTORY_RECORDS` lines.
    pub fn append_to(path: &Path, record: &Record) -> io::Result<()> {
        Self::append_to_with_limit(path, record, MAX_HISTORY_RECORDS)
    }

    pub(crate) fn append_to_with_limit(
        path: &Path,
        record: &Record,
        max_records: usize,
    ) -> io::Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let _lock = FileLock::acquire(path)?;
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        let mut line = record.to_line();
        line.push('\n');
        file.write_all(line.as_bytes())?;
        file.flush()?;
        drop(file);

        if max_records > 0 {
            let text = fs::read_to_string(path)?;
            let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).collect();
            if lines.len() > max_records {
                let keep = &lines[lines.len() - max_records..];
                let mut content = keep.join("\n");
                content.push('\n');
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "history.tsv".to_owned());
                let tmp = path.with_file_name(format!(
                    ".{name}.{}.{}.tmp",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0)
                ));
                if let Err(err) = fs::write(&tmp, content) {
                    let _ = fs::remove_file(&tmp);
                    return Err(err);
                }
                if let Err(err) = fs::rename(&tmp, path) {
                    let _ = fs::remove_file(&tmp);
                    return Err(err);
                }
            }
        }
        Ok(())
    }
}

/// Advisory lock based on an atomically-created sibling file. It needs no
/// platform-specific APIs and cleans itself up via `Drop`.
struct FileLock {
    path: PathBuf,
}

impl FileLock {
    fn acquire(target: &Path) -> io::Result<Self> {
        let name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "history.tsv".to_owned());
        let path = target.with_file_name(format!(".{name}.lock"));
        let start = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Ok(Self { path }),
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    let stale = fs::metadata(&path)
                        .and_then(|meta| meta.modified())
                        .ok()
                        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
                        .is_some_and(|age| age > LOCK_STALE_AFTER);
                    if stale {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                    if start.elapsed() >= LOCK_WAIT {
                        return Err(io::Error::new(
                            io::ErrorKind::WouldBlock,
                            format!("history is busy (lock file {})", path.display()),
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(err) => return Err(err),
            }
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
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
            weak_keys: vec![('e', 2), ('r', 1)],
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
        assert_eq!(line.split('\t').count(), 12);
        let parsed = Record::from_line(&line).unwrap();
        assert_eq!(parsed.timestamp, record.timestamp);
        assert_eq!(parsed.descriptor, "time 30");
        assert!((parsed.wpm - 84.125).abs() < 1e-9);
        assert!((parsed.accuracy - 96.25).abs() < 1e-9);
        assert_eq!(parsed.chars_correct, 140);
        assert_eq!(parsed.chars_extra, 1);
        assert_eq!(parsed.weak_keys, vec![('e', 2), ('r', 1)]);
    }

    #[test]
    fn legacy_eleven_column_lines_still_load() {
        let line = "1700000000\twords 25\t60.0\t65.0\t95.0\t80.0\t25.0\t120\t4\t1\t2";
        let parsed = Record::from_line(line).unwrap();
        assert_eq!(parsed.descriptor, "words 25");
        assert!(parsed.weak_keys.is_empty());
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

    #[test]
    fn history_rotates_to_the_configured_bound() {
        let dir = temp_dir("rotate");
        let path = dir.join("history.tsv");
        for i in 0..7 {
            let mut record = sample("words 10", i as f64 + 10.0);
            record.timestamp = 100 + i;
            History::append_to_with_limit(&path, &record, 3).unwrap();
        }
        let loaded = History::load(&path);
        assert_eq!(loaded.total(), 3);
        let timestamps: Vec<u64> = loaded.records().iter().map(|r| r.timestamp).collect();
        assert_eq!(timestamps, vec![104, 105, 106]);
        assert!(
            !fs::read_dir(&dir)
                .unwrap()
                .filter_map(Result::ok)
                .any(|e| e.file_name().to_string_lossy().contains(".lock")),
            "lock file should be cleaned up"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn concurrent_appends_are_serialized_and_not_lost() {
        let dir = temp_dir("concurrent");
        let path = dir.join("history.tsv");
        let mut handles = Vec::new();
        for worker in 0..4u64 {
            let path = path.clone();
            handles.push(std::thread::spawn(move || {
                for item in 0..25u64 {
                    let mut record = sample("words 25", 40.0 + item as f64);
                    record.timestamp = worker * 100 + item;
                    History::append_to_with_limit(&path, &record, 1000).unwrap();
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let loaded = History::load(&path);
        assert_eq!(loaded.total(), 100);
        assert!(
            !fs::read_dir(&dir)
                .unwrap()
                .filter_map(Result::ok)
                .any(|e| e.file_name().to_string_lossy().contains(".lock")),
            "lock file should be cleaned up"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stats_aggregates_cover_recent_bests_trend_and_weak_keys() {
        let mut history = History::default();
        history.push(sample("time 30", 50.0));
        let mut better = sample("time 30", 80.0);
        better.weak_keys = vec![('a', 3), ('e', 1)];
        better.accuracy = 90.0;
        better.timestamp = 2;
        history.push(better);
        let mut other = sample("words 25", 60.0);
        other.accuracy = 100.0;
        other.weak_keys = vec![('e', 2), ('t', 1)];
        other.timestamp = 3;
        history.push(other);

        assert_eq!(history.average_wpm(), Some((50.0 + 80.0 + 60.0) / 3.0));
        assert!((history.average_accuracy().unwrap() - (96.25 + 90.0 + 100.0) / 3.0).abs() < 1e-9);
        assert_eq!(history.best_overall(), Some(80.0));
        assert_eq!(
            history.personal_bests(),
            vec![("time 30".to_owned(), 80.0), ("words 25".to_owned(), 60.0)]
        );
        let recent = history.recent(2);
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].descriptor, "words 25");
        assert_eq!(history.wpm_trend(2), vec![80.0, 60.0]);
        assert_eq!(history.weak_keys(2), vec![('e', 5), ('a', 3)]);
    }
}
