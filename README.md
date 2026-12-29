# key

<p align="center">
  <img src="assets/key.png" alt="key terminal typing trainer" width="900" />
</p>

<p align="center">
  A tiny, beautiful typing trainer for the terminal.
</p>

## Preview

<p align="center">
  <img src="assets/home.png" alt="key home screen" width="49%" />
  <img src="assets/typing.png" alt="key typing screen" width="49%" />
</p>

`key` is a Monkeytype-inspired typing test that runs as a lightweight native TUI.
No browser. No Electron. No runtime.

## Highlights

- **Lightweight native binary** — Rust + Ratatui + Crossterm.
- **Tiny footprint** — ~0.6 MB release binary (x86_64 Linux, stripped) and ~3 MB peak RAM in a 100x30 terminal (measured on the dev machine).
- **Typing modes** — `time` (15/30/60/120), `words` (10/25/50/100), `quote` (short/medium/long), plus one-off **custom text** from the CLI, a file, stdin, or bracketed paste.
- **Live feedback** — WPM, accuracy, timer/progress, and clear typed/typo styling.
- **Results** — WPM, raw WPM, accuracy, consistency, char breakdown, personal best, weak keys, graph.
- **Progress stats** — a `stats` screen with averages, per-mode personal bests, weak keys, and recent runs.
- **Weak-key tracking** — mistyped target characters are recorded and summarized per test and across history.
- **8 themes** — truecolor themes with automatic xterm-256 fallback, Catppuccin Mocha by default.
- **No runtime assets** — built-in word list and quotes.
- **Optional persistence** — config/history saved locally (or disabled with `--no-save`); history is bounded and legacy-compatible.

## Install

### Linux / macOS

```bash
curl -fsSL https://raw.githubusercontent.com/12errh/key/main/install.sh | sh
```

The installer detects Linux glibc/musl and x86_64/aarch64, downloads the matching release archive with its `.sha256` file, verifies the SHA-256 checksum, and installs to `/usr/local/bin` or `~/.local/bin`.

Then run:

```bash
key
```

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/12errh/key/main/install.ps1 | iex
```

Supports x86_64 and ARM64 Windows, verifies the SHA-256 checksum, and installs to `%LOCALAPPDATA%\key\bin`.

Then run:

```powershell
key
```

### From source

```bash
git clone https://github.com/12errh/key.git
cd key
cargo build --release
```

Run it:

```bash
# Linux / macOS
./target/release/key

# Windows
.\target\release\key.exe
```

The release profile is tuned for size (`opt-level = "z"`, fat LTO, `codegen-units = 1`, `panic = "abort"`, `strip = true`).

## Usage

```bash
key                         # start the TUI
key --mode words --words 25
key --time 60
key --quote short
key --theme nord
key --text "practice deliberately, type beautifully"
key --file notes.txt
echo "hello world" | key --file -
key --no-save
key --themes
key --help
```

## Controls

### Home

| Key | Action |
|---|---|
| `Enter` | Start test |
| `Tab` / `←` `→` | Change mode |
| `↑` `↓` | Change option |
| `t` | Cycle theme |
| `p` | Toggle punctuation |
| `n` | Toggle numbers |
| `s` | Toggle live stats |
| `a` | Open stats screen |
| Paste | Start a custom-text test |
| `?` | Help (`Esc`, `Enter` or `?` closes) |
| `Esc` / `q` | Quit |

### Typing

| Key | Action |
|---|---|
| Type | Start/continue typing |
| `Backspace` | Fix a typo |
| `Ctrl+W` | Clear current word |
| `Tab` | New/replay test |
| `Esc` | Back home |
| `Ctrl+C` | Quit |

### Results

| Key | Action |
|---|---|
| `Enter` / `Tab` | Next test |
| `Esc` | Home |
| `Ctrl+C` | Quit |

### Stats

| Key | Action |
|---|---|
| `Esc` | Home |
| `Enter` / `Tab` | Next test |
| `Ctrl+C` | Quit |

Global shortcuts also work anywhere: `Ctrl+T` theme, `Ctrl+P` punctuation, `Ctrl+N` numbers, `Ctrl+L` live stats, `Ctrl+C` quit.

## Custom text

There are three ways to practice your own text:

- `key --text "some words"` starts immediately with normalized custom text.
- `key --file notes.txt` reads text from a file; use `--file -` to read stdin.
- Paste text on the home, results, or stats screen using your terminal's bracketed paste.

Custom text must be printable ASCII. Whitespace runs are collapsed into single spaces, punctuation and number modifiers are ignored, and the test is recorded under the `custom` descriptor. `Tab` replays the same custom text; `Esc` back home clears it and returns to the configured mode.

## CLI options

```text
-h, --help             Show help
-V, --version          Print version
    --themes           List themes
    --theme <name>     Start with a theme
    --mode <mode>      time | words | quote
    --time <seconds>   15, 30, 60, 120
    --words <count>    10, 25, 50, 100
    --quote <length>   short | medium | long
    --punctuation      Enable punctuation
    --numbers          Enable numbers
    --live-stats       Show live WPM/accuracy
    --no-live-stats    Hide live WPM/accuracy
    --animations       Enable subtle motion
    --no-animations    Disable brand blink and liquid caret
    --text <text>      Custom text (printable ASCII; starts immediately)
    --file <path>      Practice text from a file, or '-' for stdin
    --no-save          Do not write config/history this session
```

Command-line flags apply to the current session only. Config/history are only written by in-app changes (and history is only written when a test finishes) unless `--no-save` is set. Changing a setting inside the app persists only that changed setting, never unrelated CLI overrides.

## Files

- Linux/macOS config: `$XDG_CONFIG_HOME/key/config` (fallback `~/.config/key/config`)
- Linux/macOS history: `$XDG_DATA_HOME/key/history.tsv` (fallback `~/.local/share/key/history.tsv`)
- Windows config: `%APPDATA%\key\config`
- Windows history: `%LOCALAPPDATA%\key\history.tsv`

Config keys: `theme`, `mode`, `time`, `words`, `quote`, `punctuation`, `numbers`, `live_stats`, `animations`.

History is a TSV with 12 columns: `timestamp, descriptor, wpm, raw, accuracy, consistency, duration, chars_correct, chars_incorrect, chars_extra, chars_missed, weak_keys`. `weak_keys` is a comma-separated list of hex character code and count pairs (for example `61:2,65:1`). Legacy 11-column lines are still read. Malformed lines are skipped, writes are serialized with a short-lived lock file, and the file is rotated to the most recent 5,000 records.

## How stats work

- **Net WPM** counts correct characters (including spaces) as 5 chars per word.
- **Raw WPM** counts all typed characters (including spaces) as 5 chars per word.
- **Accuracy** is based on correct vs incorrect typed characters.
- **Backspace** can fix text, but corrected mistakes still count in accuracy and weak-key counts.
- **Weak keys** count the expected character that was mistyped (not the wrong key pressed), ranked across a test and across history.
- **Descriptors** include modifiers for generated tests, e.g. `time 30 +punct`, `words 25 +numbers`, so personal bests stay per setup. Unmodified and quote descriptors keep the short form (`time 30`, `quote short`).

## Terminal notes

- Minimum supported terminal size is 60x20 cells; smaller terminals show a clear warning.
- Truecolor is used when the terminal advertises it (`COLORTERM=truecolor`/`24bit`, direct-color terms, Windows Terminal); otherwise every theme automatically maps to the nearest xterm-256 indexed colours.
- `--no-animations` disables the brand blink and liquid caret while keeping the static typing caret. Animation state is also saved in the config as `animations`.
- The terminal and bracketed-paste mode are restored on exit and on panic.

## Development

```bash
cargo fmt --all -- --check
cargo test --all
cargo clippy --all-targets --locked -- -D warnings
cargo build --release
```

The test suite includes unit tests plus integration tests in `tests/` covering the CLI binary, custom-text/paste flows, persistence, and buffer-level rendering at minimum and larger terminal sizes. CI runs formatting, clippy, tests on Linux/macOS/Windows, an MSRV 1.88 check, and a release build.

Project layout:

```text
src/
  app.rs      # app state / input handling
  cli.rs      # CLI parsing and help
  config.rs   # config load/save
  content.rs  # modes, word list, quotes, generator
  engine.rs   # typing engine and metrics
  history.rs  # TSV history, personal bests, aggregate stats
  themes.rs   # built-in themes and 256-color adaptation
  ui/         # Ratatui rendering
tests/        # CLI, custom text, persistence, rendering integration tests
```

## For AI assistants

LLM-friendly project context is available in [`llms.txt`](llms.txt) (and the identically named [`llm.txt`](llm.txt)).

## License

[MIT](LICENSE)
