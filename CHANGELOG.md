# Changelog

All notable changes to `key` are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Custom-text practice: `--text <text>`, `--file <path>` (with `-` for stdin),
  and bracketed-paste input on the home, results, and stats screens. Custom
  text is ASCII-only, whitespace-normalized, replayable with `Tab`, and
  recorded under the `custom` descriptor.
- Progress stats screen (`a` from home) with average WPM/accuracy, overall and
  per-mode personal bests, aggregated weak keys, and recent runs.
- Weak-key tracking: expected characters that were mistyped are recorded per
  test (shown on results and stats) and saved in a backward-compatible 12th
  history column. Legacy 11-column history files still load.
- `--animations` / `--no-animations` and the `animations` config key to disable
  the home brand blink, liquid caret pulse, and idle redraws.
- Automatic xterm-256 palette fallback when the terminal does not advertise
  truecolor.
- Non-fatal startup/save notices for unreadable config or history files; the
  session keeps running in memory and prompts are shown on the bottom row.
- Checksum-verified installers with Linux glibc/musl and x86_64/aarch64
  selection (`install.sh`) and x86_64/ARM64 support (`install.ps1`).
- Linux aarch64 (gnu and musl) and Windows ARM64 release artifacts, each with
  a `.sha256` sidecar, plus pre-release format/clippy/test gates.
- Integration test suite under `tests/` covering CLI behavior, custom text and
  paste flows, persistence, and rendering at minimum/larger sizes and in all
  themes.
- `CHANGELOG.md` and expanded AI context in `llms.txt`/`llm.txt`.

### Changed

- Command-line flags are now a session-only overlay: in-app changes persist
  only the field changed in-app and never write unrelated CLI overrides.
- History writes are serialized with a sibling lock file and rotated to the
  most recent 5,000 records.
- Modifier-aware descriptors append `+punct`/`+numbers` to time/words tests so
  personal bests are tracked per setup; unmodified and quote descriptors keep
  their previous form.
- Help overlay lists the stats shortcut and custom-text paste; help text is
  kept to 80 columns.
- Installer and release workflows cover macOS, Windows, and Linux across
  x86_64/aarch64 (glibc/musl); CI runs clippy with `-D warnings`, tests on
  Linux/macOS/Windows, an MSRV 1.88 check, and a release build.

### Fixed

- Timed tests no longer overcount missed characters when the 1,000-word pool
  is exhausted.
- Corrected mistakes remain counted in accuracy and weak-key totals even after
  backspace correction.
- Terminal and bracketed-paste modes are restored on panic; stdin/file errors
  are reported before the TUI starts.

## [0.1.1] - 2026-12-26

### Added

- Windows support, PowerShell installer, and Windows release artifact.
- TUI screenshots in the README.

## [0.1.0] - 2026-12-26

### Added

- Initial release: lightweight Rust + Ratatui terminal typing trainer with
  time, words, and quote modes, 8 themes, live stats, results with graph,
  local config/history, and size-tuned release profile.
