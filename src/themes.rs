//! Curated colour themes.
//!
//! Every colour is truecolor RGB. Themes are plain `const` data so cycling
//! costs nothing at runtime.

use ratatui::style::Color;

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Stable identifier used in the config file and on the command line.
    pub id: &'static str,
    /// Human readable name shown in the interface.
    pub label: &'static str,
    /// Screen background.
    pub bg: Color,
    /// Slightly raised background for cards and overlays.
    pub panel: Color,
    /// Borders, secondary surfaces and quiet bars.
    pub surface: Color,
    /// Correctly typed text.
    pub text: Color,
    /// Untyped text.
    pub sub: Color,
    /// Hints, labels and footer text.
    pub muted: Color,
    /// Primary highlight: caret, active options, logo, chart line.
    pub accent: Color,
    /// Secondary highlight: secondary chart series and badges.
    pub alt: Color,
    /// Mistakes.
    pub error: Color,
    /// Successful states.
    pub success: Color,
}

pub const THEMES: &[Theme] = &[
    Theme {
        id: "mocha",
        label: "Catppuccin Mocha",
        bg: Color::Rgb(0x1e, 0x1e, 0x2e),
        panel: Color::Rgb(0x18, 0x18, 0x25),
        surface: Color::Rgb(0x31, 0x32, 0x44),
        text: Color::Rgb(0xcd, 0xd6, 0xf4),
        sub: Color::Rgb(0x6c, 0x70, 0x86),
        muted: Color::Rgb(0x58, 0x5b, 0x70),
        accent: Color::Rgb(0xf9, 0xe2, 0xaf),
        alt: Color::Rgb(0x89, 0xb4, 0xfa),
        error: Color::Rgb(0xf3, 0x8b, 0xa8),
        success: Color::Rgb(0xa6, 0xe3, 0xa1),
    },
    Theme {
        id: "monkeytype",
        label: "Monkeytype",
        bg: Color::Rgb(0x32, 0x34, 0x37),
        panel: Color::Rgb(0x2c, 0x2e, 0x31),
        surface: Color::Rgb(0x3a, 0x3c, 0x40),
        text: Color::Rgb(0xd1, 0xd0, 0xc5),
        sub: Color::Rgb(0x64, 0x66, 0x69),
        muted: Color::Rgb(0x4c, 0x4e, 0x52),
        accent: Color::Rgb(0xe2, 0xb7, 0x14),
        alt: Color::Rgb(0x7f, 0xb4, 0xca),
        error: Color::Rgb(0xca, 0x47, 0x54),
        success: Color::Rgb(0x7f, 0xb4, 0xca),
    },
    Theme {
        id: "tokyo",
        label: "Tokyo Night",
        bg: Color::Rgb(0x1a, 0x1b, 0x26),
        panel: Color::Rgb(0x16, 0x16, 0x1e),
        surface: Color::Rgb(0x29, 0x2e, 0x42),
        text: Color::Rgb(0xc0, 0xca, 0xf5),
        sub: Color::Rgb(0x56, 0x5f, 0x89),
        muted: Color::Rgb(0x41, 0x48, 0x6b),
        accent: Color::Rgb(0x7a, 0xa2, 0xf7),
        alt: Color::Rgb(0xbb, 0x9a, 0xf7),
        error: Color::Rgb(0xf7, 0x76, 0x8e),
        success: Color::Rgb(0x9e, 0xce, 0x6a),
    },
    Theme {
        id: "nord",
        label: "Nord",
        bg: Color::Rgb(0x2e, 0x34, 0x40),
        panel: Color::Rgb(0x27, 0x2c, 0x36),
        surface: Color::Rgb(0x3b, 0x42, 0x52),
        text: Color::Rgb(0xec, 0xef, 0xf4),
        sub: Color::Rgb(0x61, 0x6e, 0x88),
        muted: Color::Rgb(0x4c, 0x56, 0x6a),
        accent: Color::Rgb(0x88, 0xc0, 0xd0),
        alt: Color::Rgb(0xb4, 0x8e, 0xad),
        error: Color::Rgb(0xbf, 0x61, 0x6a),
        success: Color::Rgb(0xa3, 0xbe, 0x8c),
    },
    Theme {
        id: "gruvbox",
        label: "Gruvbox Dark",
        bg: Color::Rgb(0x28, 0x28, 0x28),
        panel: Color::Rgb(0x1d, 0x20, 0x21),
        surface: Color::Rgb(0x3c, 0x38, 0x36),
        text: Color::Rgb(0xeb, 0xdb, 0xb2),
        sub: Color::Rgb(0x92, 0x83, 0x74),
        muted: Color::Rgb(0x66, 0x5c, 0x54),
        accent: Color::Rgb(0xfa, 0xbd, 0x2f),
        alt: Color::Rgb(0x83, 0xa5, 0x98),
        error: Color::Rgb(0xfb, 0x49, 0x34),
        success: Color::Rgb(0xb8, 0xbb, 0x26),
    },
    Theme {
        id: "rosepine",
        label: "Rosé Pine",
        bg: Color::Rgb(0x19, 0x17, 0x24),
        panel: Color::Rgb(0x1f, 0x1d, 0x2e),
        surface: Color::Rgb(0x26, 0x23, 0x3a),
        text: Color::Rgb(0xe0, 0xde, 0xf4),
        sub: Color::Rgb(0x6e, 0x6a, 0x86),
        muted: Color::Rgb(0x52, 0x4f, 0x67),
        accent: Color::Rgb(0xf6, 0xc1, 0x77),
        alt: Color::Rgb(0xc4, 0xa7, 0xe7),
        error: Color::Rgb(0xeb, 0x6f, 0x92),
        success: Color::Rgb(0x9c, 0xcf, 0xd8),
    },
    Theme {
        id: "dracula",
        label: "Dracula",
        bg: Color::Rgb(0x28, 0x2a, 0x36),
        panel: Color::Rgb(0x21, 0x22, 0x2c),
        surface: Color::Rgb(0x44, 0x47, 0x5a),
        text: Color::Rgb(0xf8, 0xf8, 0xf2),
        sub: Color::Rgb(0x62, 0x72, 0xa4),
        muted: Color::Rgb(0x4d, 0x50, 0x67),
        accent: Color::Rgb(0xbd, 0x93, 0xf9),
        alt: Color::Rgb(0x8b, 0xe9, 0xfd),
        error: Color::Rgb(0xff, 0x55, 0x55),
        success: Color::Rgb(0x50, 0xfa, 0x7b),
    },
    Theme {
        id: "everforest",
        label: "Everforest",
        bg: Color::Rgb(0x2d, 0x35, 0x3b),
        panel: Color::Rgb(0x27, 0x2e, 0x33),
        surface: Color::Rgb(0x34, 0x3f, 0x44),
        text: Color::Rgb(0xd3, 0xc6, 0xaa),
        sub: Color::Rgb(0x85, 0x92, 0x89),
        muted: Color::Rgb(0x5c, 0x6a, 0x72),
        accent: Color::Rgb(0xdb, 0xbc, 0x7f),
        alt: Color::Rgb(0x83, 0xc0, 0x92),
        error: Color::Rgb(0xe6, 0x7e, 0x80),
        success: Color::Rgb(0xa7, 0xc0, 0x80),
    },
];

impl Theme {
    pub fn by_id(id: &str) -> Option<&'static Theme> {
        let wanted = id.trim().to_ascii_lowercase();
        THEMES.iter().find(|theme| theme.id == wanted)
    }

    /// Index of the next theme after `current`, wrapping around.
    pub fn next_index(current: usize) -> usize {
        (current + 1) % THEMES.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_ids_are_unique_and_resolvable() {
        for (i, theme) in THEMES.iter().enumerate() {
            assert_eq!(Theme::by_id(theme.id).map(|t| t.id), Some(theme.id));
            assert_ne!(Theme::next_index(i), usize::MAX);
        }
        let mut ids: Vec<_> = THEMES.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn lookup_is_trimmed_and_case_insensitive() {
        assert_eq!(Theme::by_id("  MoChA ").unwrap().id, "mocha");
        assert!(Theme::by_id("does-not-exist").is_none());
    }
}
