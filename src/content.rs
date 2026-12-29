//! Words, quotes, random numbers and test generation.

use std::time::{SystemTime, UNIX_EPOCH};

pub const TIME_OPTIONS: [u64; 4] = [15, 30, 60, 120];
pub const WORD_OPTIONS: [usize; 4] = [10, 25, 50, 100];
/// A time test streams words until the clock runs out. At 300 wpm a 120 second
/// test needs 600 words, so a pool of 1000 leaves plenty of headroom.
pub const TIME_POOL_WORDS: usize = 1000;
pub const MAX_EXTRA_CHARS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Time,
    Words,
    Quote,
    /// A one-off test built from user-supplied text (`--text`, `--file` or
    /// bracketed paste). Not part of the home-screen mode cycle.
    Custom,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Time, Mode::Words, Mode::Quote];

    pub const fn id(self) -> &'static str {
        match self {
            Mode::Time => "time",
            Mode::Words => "words",
            Mode::Quote => "quote",
            Mode::Custom => "custom",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Mode::Time => "time",
            Mode::Words => "words",
            Mode::Quote => "quote",
            Mode::Custom => "custom",
        }
    }

    pub fn from_id(value: &str) -> Option<Mode> {
        match value.trim().to_ascii_lowercase().as_str() {
            "time" => Some(Mode::Time),
            "words" => Some(Mode::Words),
            "quote" => Some(Mode::Quote),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Mode::Time => 0,
            Mode::Words => 1,
            Mode::Quote => 2,
            Mode::Custom => 0,
        }
    }

    pub fn from_index(index: usize) -> Mode {
        Mode::ALL[index % Mode::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteLength {
    Short,
    Medium,
    Long,
}

impl QuoteLength {
    pub const ALL: [QuoteLength; 3] = [QuoteLength::Short, QuoteLength::Medium, QuoteLength::Long];

    pub const fn id(self) -> &'static str {
        match self {
            QuoteLength::Short => "short",
            QuoteLength::Medium => "medium",
            QuoteLength::Long => "long",
        }
    }

    pub fn from_id(value: &str) -> Option<QuoteLength> {
        match value.trim().to_ascii_lowercase().as_str() {
            "short" => Some(QuoteLength::Short),
            "medium" => Some(QuoteLength::Medium),
            "long" => Some(QuoteLength::Long),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            QuoteLength::Short => 0,
            QuoteLength::Medium => 1,
            QuoteLength::Long => 2,
        }
    }

    pub fn from_index(index: usize) -> QuoteLength {
        QuoteLength::ALL[index % QuoteLength::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestSettings {
    pub mode: Mode,
    pub time_secs: u64,
    pub word_count: usize,
    pub quote_length: QuoteLength,
    pub punctuation: bool,
    pub numbers: bool,
}

impl TestSettings {
    /// Stable key used for personal bests and history.
    ///
    /// Modifier flags are appended for generated tests so a punctuation run
    /// does not share a personal best with a plain run. Quotes ignore those
    /// options, so they keep their legacy two-token descriptor. An unmodified
    /// test keeps the exact legacy descriptor (`time 30`, `words 25`, ...).
    pub fn descriptor(&self) -> String {
        let mut out = match self.mode {
            Mode::Time => format!("time {}", self.time_secs),
            Mode::Words => format!("words {}", self.word_count),
            Mode::Quote => format!("quote {}", self.quote_length.id()),
            Mode::Custom => "custom".to_owned(),
        };
        if matches!(self.mode, Mode::Time | Mode::Words) {
            if self.punctuation {
                out.push_str(" +punct");
            }
            if self.numbers {
                out.push_str(" +numbers");
            }
        }
        out
    }
}

/// Normalize user-supplied custom text into words.
///
/// Only printable ASCII is accepted (the typing engine is byte-oriented, and
/// terminal cell widths for arbitrary Unicode would make alignment ambiguous).
/// Any run of whitespace separates words; empty input is rejected.
pub fn custom_words(text: &str) -> Result<Vec<String>, String> {
    if text.chars().any(|ch| !ch.is_ascii() && !ch.is_whitespace()) {
        return Err("custom text must be printable ASCII only".to_owned());
    }
    if text
        .chars()
        .any(|ch| ch.is_ascii_control() && !ch.is_whitespace())
    {
        return Err("custom text contains unsupported control characters".to_owned());
    }
    let words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
    if words.is_empty() {
        return Err("custom text is empty".to_owned());
    }
    Ok(words)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub text: &'static str,
    pub author: &'static str,
}

pub struct GeneratedTest {
    pub words: Vec<String>,
    pub quote: Option<Quote>,
}

/// Small, fast SplitMix64 generator. It keeps the binary dependency-free and
/// is deterministic for a given seed, which makes tests reproducible.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub const fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn from_entropy() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x6b65_7921_7479_7065);
        let stack = &nanos as *const u64 as u64;
        Self::from_seed(nanos ^ ((std::process::id() as u64) << 32) ^ stack.rotate_left(17))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform-ish value in `0..n`. Returns 0 when `n == 0`.
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    pub fn chance(&mut self, percent: u8) -> bool {
        self.below(100) < percent as usize
    }
}

/// Generate a fresh test. Quote text is never decorated; punctuation and
/// numbers apply to the generated `time` and `words` modes.
pub fn generate(settings: &TestSettings, rng: &mut Rng) -> GeneratedTest {
    match settings.mode {
        Mode::Quote => {
            let quote = pick_quote(settings.quote_length, rng);
            GeneratedTest {
                words: quote.text.split_whitespace().map(str::to_owned).collect(),
                quote: Some(quote),
            }
        }
        Mode::Time | Mode::Words => {
            let count = if settings.mode == Mode::Time {
                TIME_POOL_WORDS
            } else {
                settings.word_count
            };
            let mut words = Vec::with_capacity(count);
            let mut previous = usize::MAX;
            for position in 0..count {
                let mut base = rng.below(WORDS.len());
                if base == previous {
                    base = (base + 1 + rng.below(WORDS.len() - 1)) % WORDS.len();
                }
                previous = base;
                words.push(decorate(
                    base,
                    position,
                    rng,
                    settings.punctuation,
                    settings.numbers,
                ));
            }
            GeneratedTest { words, quote: None }
        }
        Mode::Custom => GeneratedTest {
            words: Vec::new(),
            quote: None,
        },
    }
}

fn decorate(
    index: usize,
    position: usize,
    rng: &mut Rng,
    punctuation: bool,
    numbers: bool,
) -> String {
    if numbers && rng.chance(18) {
        let digits = 1 + rng.below(4);
        let mut out = String::with_capacity(digits);
        out.push((b'1' + rng.below(9) as u8) as char);
        for _ in 1..digits {
            out.push((b'0' + rng.below(10) as u8) as char);
        }
        return out;
    }
    let base = WORDS[index];
    if !punctuation {
        return base.to_owned();
    }

    let capitalize = position == 0 || rng.chance(35);
    let mut core = String::with_capacity(base.len());
    let mut chars = base.chars();
    if let Some(first) = chars.next() {
        if capitalize {
            core.extend(first.to_uppercase());
        } else {
            core.push(first);
        }
        core.push_str(chars.as_str());
    }

    let suffix_roll = rng.below(100);
    let suffix = match suffix_roll {
        0..=14 => Some('.'),
        15..=25 => Some(','),
        26..=30 => Some(';'),
        31..=34 => Some(':'),
        35..=37 => Some('!'),
        38..=40 => Some('?'),
        _ => None,
    };

    let wrap = rng.below(100);
    let mut out = String::with_capacity(base.len() + 4);
    if wrap < 8 {
        out.push('"');
        out.push_str(&core);
        if let Some(mark) = suffix {
            out.push(mark);
        }
        out.push('"');
    } else if wrap < 14 {
        out.push('(');
        out.push_str(&core);
        out.push(')');
        if let Some(mark) = suffix {
            out.push(mark);
        }
    } else {
        out.push_str(&core);
        if let Some(mark) = suffix {
            out.push(mark);
        }
    }
    out
}

fn pick_quote(length: QuoteLength, rng: &mut Rng) -> Quote {
    let pool: &[Quote] = match length {
        QuoteLength::Short => SHORT_QUOTES,
        QuoteLength::Medium => MEDIUM_QUOTES,
        QuoteLength::Long => LONG_QUOTES,
    };
    pool[rng.below(pool.len())]
}

pub const WORDS: &[&str] = &[
    "about",
    "above",
    "across",
    "after",
    "again",
    "against",
    "algorithm",
    "almost",
    "already",
    "also",
    "always",
    "among",
    "another",
    "answer",
    "anyone",
    "appear",
    "apply",
    "argument",
    "array",
    "around",
    "arrive",
    "async",
    "await",
    "back",
    "balance",
    "base",
    "because",
    "become",
    "before",
    "begin",
    "behind",
    "believe",
    "below",
    "bench",
    "between",
    "binary",
    "bit",
    "branch",
    "break",
    "bring",
    "buffer",
    "build",
    "byte",
    "cache",
    "call",
    "cargo",
    "carry",
    "case",
    "cause",
    "change",
    "channel",
    "check",
    "child",
    "choice",
    "class",
    "clean",
    "clear",
    "client",
    "clock",
    "clone",
    "close",
    "closure",
    "cloud",
    "code",
    "commit",
    "common",
    "compile",
    "compiler",
    "complete",
    "concept",
    "config",
    "consider",
    "console",
    "contain",
    "continue",
    "copy",
    "could",
    "count",
    "cover",
    "create",
    "cursor",
    "cycle",
    "data",
    "debug",
    "decide",
    "declare",
    "default",
    "define",
    "delete",
    "design",
    "detail",
    "develop",
    "device",
    "differ",
    "direct",
    "display",
    "docker",
    "document",
    "domain",
    "double",
    "drive",
    "during",
    "each",
    "early",
    "edit",
    "editor",
    "effect",
    "either",
    "element",
    "empty",
    "encode",
    "endpoint",
    "engine",
    "enough",
    "enter",
    "entry",
    "enum",
    "environment",
    "equal",
    "error",
    "escape",
    "event",
    "every",
    "exact",
    "example",
    "except",
    "exist",
    "expect",
    "export",
    "express",
    "extend",
    "extra",
    "fetch",
    "field",
    "file",
    "filter",
    "final",
    "find",
    "first",
    "float",
    "floor",
    "focus",
    "folder",
    "follow",
    "format",
    "forward",
    "frame",
    "friend",
    "front",
    "full",
    "function",
    "future",
    "game",
    "gather",
    "general",
    "generic",
    "given",
    "global",
    "graph",
    "great",
    "group",
    "grow",
    "handle",
    "happen",
    "hardware",
    "hash",
    "have",
    "header",
    "hello",
    "helper",
    "hidden",
    "higher",
    "history",
    "holder",
    "import",
    "index",
    "inner",
    "input",
    "inside",
    "install",
    "instance",
    "integer",
    "interface",
    "invalid",
    "invoke",
    "issue",
    "iterate",
    "iterator",
    "itself",
    "join",
    "kernel",
    "keystroke",
    "know",
    "language",
    "large",
    "last",
    "later",
    "lambda",
    "learn",
    "leave",
    "length",
    "less",
    "letter",
    "level",
    "lifetime",
    "light",
    "limit",
    "linear",
    "link",
    "linux",
    "list",
    "listen",
    "little",
    "local",
    "logic",
    "long",
    "look",
    "loop",
    "lower",
    "machine",
    "macro",
    "main",
    "maintain",
    "make",
    "manage",
    "many",
    "mapping",
    "match",
    "material",
    "maybe",
    "mean",
    "memory",
    "merge",
    "message",
    "method",
    "middle",
    "might",
    "minute",
    "mirror",
    "missing",
    "module",
    "moment",
    "monitor",
    "more",
    "most",
    "move",
    "much",
    "mutex",
    "name",
    "native",
    "need",
    "nested",
    "network",
    "never",
    "night",
    "node",
    "none",
    "normal",
    "note",
    "nothing",
    "notice",
    "number",
    "object",
    "offer",
    "offset",
    "often",
    "only",
    "open",
    "operate",
    "option",
    "order",
    "other",
    "output",
    "outside",
    "over",
    "owner",
    "package",
    "page",
    "pair",
    "panel",
    "parse",
    "parser",
    "patch",
    "path",
    "pattern",
    "pause",
    "people",
    "perform",
    "perhaps",
    "period",
    "place",
    "plan",
    "platform",
    "play",
    "please",
    "point",
    "pointer",
    "policy",
    "pool",
    "port",
    "position",
    "possible",
    "power",
    "practice",
    "prefer",
    "prefix",
    "present",
    "pretty",
    "prevent",
    "print",
    "private",
    "problem",
    "process",
    "produce",
    "program",
    "project",
    "promise",
    "prompt",
    "proper",
    "protect",
    "protocol",
    "provide",
    "public",
    "publish",
    "pull",
    "python",
    "query",
    "queue",
    "quick",
    "quiet",
    "quite",
    "raise",
    "random",
    "range",
    "rather",
    "reach",
    "read",
    "reader",
    "ready",
    "really",
    "reason",
    "rebuild",
    "receive",
    "record",
    "recover",
    "reduce",
    "refactor",
    "reference",
    "reflect",
    "regex",
    "region",
    "release",
    "remain",
    "remember",
    "remote",
    "remove",
    "render",
    "repeat",
    "replace",
    "reply",
    "report",
    "repository",
    "request",
    "require",
    "reset",
    "resolve",
    "resource",
    "response",
    "rest",
    "result",
    "return",
    "reverse",
    "review",
    "right",
    "room",
    "round",
    "route",
    "router",
    "rule",
    "runtime",
    "rust",
    "safe",
    "same",
    "sample",
    "scale",
    "scan",
    "schedule",
    "schema",
    "scope",
    "script",
    "search",
    "second",
    "secret",
    "section",
    "secure",
    "seed",
    "select",
    "send",
    "sense",
    "sequence",
    "serial",
    "server",
    "service",
    "session",
    "set",
    "setting",
    "share",
    "shell",
    "short",
    "should",
    "show",
    "signal",
    "similar",
    "simple",
    "since",
    "single",
    "size",
    "skill",
    "slice",
    "small",
    "socket",
    "software",
    "solve",
    "some",
    "source",
    "space",
    "spawn",
    "speed",
    "split",
    "stack",
    "stand",
    "standard",
    "start",
    "state",
    "statement",
    "static",
    "stay",
    "step",
    "still",
    "stop",
    "storage",
    "store",
    "story",
    "stream",
    "string",
    "struct",
    "structure",
    "study",
    "style",
    "submit",
    "success",
    "such",
    "suggest",
    "support",
    "surface",
    "switch",
    "symbol",
    "sync",
    "syntax",
    "system",
    "table",
    "take",
    "talk",
    "target",
    "task",
    "teach",
    "team",
    "term",
    "terminal",
    "test",
    "text",
    "than",
    "thank",
    "that",
    "their",
    "them",
    "then",
    "there",
    "these",
    "they",
    "thing",
    "think",
    "this",
    "thread",
    "three",
    "through",
    "throw",
    "time",
    "timer",
    "title",
    "today",
    "token",
    "tool",
    "topic",
    "total",
    "trace",
    "track",
    "traits",
    "transform",
    "tree",
    "trigger",
    "tuple",
    "turn",
    "type",
    "under",
    "understand",
    "union",
    "unique",
    "unit",
    "unknown",
    "unless",
    "until",
    "update",
    "upload",
    "upper",
    "usage",
    "useful",
    "user",
    "using",
    "valid",
    "value",
    "variable",
    "vector",
    "verify",
    "version",
    "very",
    "video",
    "view",
    "virtual",
    "visit",
    "voice",
    "wait",
    "walk",
    "want",
    "warn",
    "watch",
    "water",
    "week",
    "weight",
    "well",
    "what",
    "when",
    "where",
    "whether",
    "which",
    "while",
    "white",
    "whole",
    "window",
    "wire",
    "with",
    "within",
    "without",
    "word",
    "work",
    "worker",
    "world",
    "would",
    "write",
    "writer",
    "wrong",
    "year",
    "yield",
    "young",
    "your",
];

pub const SHORT_QUOTES: &[Quote] = &[
    Quote {
        text: "Talk is cheap. Show me the code.",
        author: "Linus Torvalds",
    },
    Quote {
        text: "Simplicity is the soul of efficiency.",
        author: "Austin Freeman",
    },
    Quote {
        text: "The best way out is always through.",
        author: "Robert Frost",
    },
    Quote {
        text: "Well done is better than well said.",
        author: "Benjamin Franklin",
    },
    Quote {
        text: "Make it work, make it right, make it fast.",
        author: "Kent Beck",
    },
    Quote {
        text: "First, solve the problem. Then, write the code.",
        author: "John Johnson",
    },
    Quote {
        text: "Stay hungry. Stay foolish.",
        author: "Steve Jobs",
    },
    Quote {
        text: "It is not enough for code to work.",
        author: "Robert C. Martin",
    },
    Quote {
        text: "Controlling complexity is the essence of computer programming.",
        author: "Brian Kernighan",
    },
    Quote {
        text: "Truth can only be found in one place: the code.",
        author: "Robert C. Martin",
    },
    Quote {
        text: "The function of good software is to make the complex appear to be simple.",
        author: "Grady Booch",
    },
    Quote {
        text: "Unix is simple. It just takes a genius to understand its simplicity.",
        author: "Dennis Ritchie",
    },
    Quote {
        text: "If you think good architecture is expensive, try bad architecture.",
        author: "Brian Foote",
    },
    Quote {
        text: "The purpose of computing is insight, not numbers.",
        author: "Richard Hamming",
    },
    Quote {
        text: "Machines take me by surprise with great frequency.",
        author: "Alan Turing",
    },
];

pub const MEDIUM_QUOTES: &[Quote] = &[
    Quote {
        text: "Any fool can write code that a computer can understand. Good programmers write code that humans can understand.",
        author: "Martin Fowler",
    },
    Quote {
        text: "Programs must be written for people to read, and incidentally for machines to execute.",
        author: "Harold Abelson",
    },
    Quote {
        text: "A language that doesn't affect the way you think about programming is not worth knowing.",
        author: "Alan Perlis",
    },
    Quote {
        text: "There are only two kinds of languages: the ones people complain about and the ones nobody uses.",
        author: "Bjarne Stroustrup",
    },
    Quote {
        text: "When to use iterative development? You should use iterative development only on projects that you want to succeed.",
        author: "Martin Fowler",
    },
    Quote {
        text: "In the beginning the Universe was created. This has made a lot of people very angry and been widely regarded as a bad move.",
        author: "Douglas Adams",
    },
    Quote {
        text: "So if you want to go fast, if you want to get done quickly, if you want your code to be easy to write, make it easy to read.",
        author: "Robert C. Martin",
    },
    Quote {
        text: "The cheapest, fastest, and most reliable components of a computer system are those that aren't there.",
        author: "Gordon Bell",
    },
    Quote {
        text: "A good programmer is someone who always looks both ways before crossing a one-way street.",
        author: "Doug Linder",
    },
    Quote {
        text: "We can only see a short distance ahead, but we can see plenty there that needs to be done.",
        author: "Alan Turing",
    },
    Quote {
        text: "Science is what we understand well enough to explain to a computer. Art is everything else we do.",
        author: "Donald Knuth",
    },
];

pub const LONG_QUOTES: &[Quote] = &[
    Quote {
        text: "We should forget about small efficiencies, say about 97% of the time: premature optimization is the root of all evil. Yet we should not pass up our opportunities in that critical 3 percent.",
        author: "Donald Knuth",
    },
    Quote {
        text: "We hold these truths to be self-evident, that all men are created equal, that they are endowed by their Creator with certain unalienable Rights, that among these are Life, Liberty and the pursuit of Happiness.",
        author: "United States Declaration of Independence",
    },
    Quote {
        text: "Four score and seven years ago our fathers brought forth on this continent, a new nation, conceived in Liberty, and dedicated to the proposition that all men are created equal.",
        author: "Abraham Lincoln",
    },
    Quote {
        text: "It was the best of times, it was the worst of times, it was the age of wisdom, it was the age of foolishness, it was the epoch of belief, it was the epoch of incredulity.",
        author: "Charles Dickens",
    },
    Quote {
        text: "There is no single development, in either technology or management technique, which by itself promises even one order of magnitude improvement in productivity, in reliability, in simplicity.",
        author: "Fred Brooks",
    },
    Quote {
        text: "The best programs are written so that computing machines can perform them quickly and so that human beings can understand them clearly. A programmer is ideally an essayist who works with traditional aesthetic and literary forms as well as mathematical concepts, to communicate the way that an algorithm works and to convince a reader that the results will be correct.",
        author: "Donald Knuth",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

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

    #[test]
    fn word_list_is_clean() {
        let mut seen = HashSet::new();
        for word in WORDS {
            assert!(word.is_ascii(), "non-ascii word: {word}");
            assert!(
                word.chars().all(|c| c.is_ascii_lowercase()),
                "unexpected chars in {word}"
            );
            assert!(seen.insert(*word), "duplicate word: {word}");
            assert!(word.len() >= 2);
        }
        assert!(WORDS.len() > 300);
    }

    #[test]
    fn quotes_are_clean_and_bucketed() {
        for (pool, (low, high)) in [
            (SHORT_QUOTES, (1, 80)),
            (MEDIUM_QUOTES, (81, 160)),
            (LONG_QUOTES, (161, 1000)),
        ] {
            assert!(pool.len() >= 6);
            for quote in pool {
                assert!(quote.text.is_ascii() && quote.author.is_ascii());
                assert_eq!(quote.text, quote.text.trim());
                let len = quote.text.len();
                assert!(
                    (low..=high).contains(&len),
                    "quote length {len} outside {low}..={high}: {}",
                    quote.text
                );
            }
        }
    }

    #[test]
    fn generation_honours_counts_and_options() {
        let mut rng = Rng::from_seed(42);
        let mut s = settings(Mode::Words);
        s.word_count = 50;
        let generated = generate(&s, &mut rng);
        assert_eq!(generated.words.len(), 50);
        assert!(generated.quote.is_none());

        let s = settings(Mode::Time);
        let generated = generate(&s, &mut rng);
        assert_eq!(generated.words.len(), TIME_POOL_WORDS);

        let mut s = settings(Mode::Quote);
        s.quote_length = QuoteLength::Medium;
        let generated = generate(&s, &mut rng);
        let quote = generated.quote.unwrap();
        assert!(MEDIUM_QUOTES.contains(&quote));
        assert_eq!(generated.words.join(" "), quote.text);
    }

    #[test]
    fn plain_words_are_never_decorated() {
        let mut rng = Rng::from_seed(7);
        for _ in 0..20 {
            let generated = generate(&settings(Mode::Words), &mut rng);
            for word in generated.words {
                assert!(word.chars().all(|c| c.is_ascii_lowercase()));
            }
        }
    }

    #[test]
    fn punctuation_and_numbers_show_up() {
        let mut s = settings(Mode::Words);
        s.word_count = 100;
        s.punctuation = true;
        s.numbers = true;
        let mut rng = Rng::from_seed(99);
        let generated = generate(&s, &mut rng);
        let has_punct = generated
            .words
            .iter()
            .any(|w| w.chars().any(|c| !c.is_ascii_alphanumeric()));
        let has_digits = generated
            .words
            .iter()
            .any(|w| w.chars().all(|c| c.is_ascii_digit()));
        assert!(has_punct);
        assert!(has_digits);
        for word in &generated.words {
            assert!(word.is_ascii());
            assert!(!word.is_empty());
            assert!(!word.contains(' '));
        }
    }

    #[test]
    fn punctuation_capitalizes_the_first_word_of_the_test() {
        let mut s = settings(Mode::Words);
        s.word_count = 10;
        s.punctuation = true;
        for seed in 0..25 {
            let mut rng = Rng::from_seed(seed);
            let generated = generate(&s, &mut rng);
            let first = &generated.words[0];
            assert!(
                first.chars().any(|c| c.is_ascii_uppercase()),
                "seed {seed}: {first:?}"
            );
        }
    }

    #[test]
    fn rng_is_deterministic() {
        let mut a = Rng::from_seed(123);
        let mut b = Rng::from_seed(123);
        for _ in 0..10 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn descriptors_include_modifiers_and_keep_legacy_plain_form() {
        let mut s = settings(Mode::Words);
        s.word_count = 25;
        assert_eq!(s.descriptor(), "words 25");
        s.punctuation = true;
        assert_eq!(s.descriptor(), "words 25 +punct");
        s.numbers = true;
        assert_eq!(s.descriptor(), "words 25 +punct +numbers");

        let mut quote = settings(Mode::Quote);
        quote.punctuation = true;
        quote.numbers = true;
        assert_eq!(quote.descriptor(), "quote short");
    }

    #[test]
    fn custom_words_normalizes_whitespace_and_rejects_bad_input() {
        let words = custom_words("  hello,   world!\nnext  ").unwrap();
        assert_eq!(words, vec!["hello,", "world!", "next"]);
        assert!(custom_words("   \n\t ").unwrap_err().contains("empty"));
        assert!(
            custom_words("héllo").unwrap_err().contains("ASCII"),
            "non-ascii must be rejected"
        );
        let custom = settings(Mode::Custom);
        assert_eq!(custom.descriptor(), "custom");
    }
}
