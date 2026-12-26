# Research: lightweight, beautiful terminal UI for `key`

## Goal

Pick the smallest practical stack for a polished Monkeytype-style typing test that runs in any modern terminal, with no runtime and minimal dependencies.

Constraints used for the decision:
- Beautiful/full-color TUI (themes, styled text, live updates).
- Lightweight: small binary, low memory/startup, few deps, no interpreter/VM.
- Installable by developers as a normal CLI/TUI binary.
- Real keyboard input (including backspace/ctrl shortcuts), resize handling.

## Candidates compared

| Stack | What it is | Why it looked good | Why not for this project |
|---|---|---:|---|
| **Rust + Ratatui + Crossterm** | Immediate-mode TUI library (Rust). Ratatui renders to a buffer; a backend draws diffs. | Native single binary, no runtime/GC, direct cell-level control, truecolor, mature widgets/layout/style APIs, active release cadence. | Rust compile time is higher than scripting stacks (build-time cost, not user cost). |
| **Go + Bubble Tea (+ Bubbles/Lip Gloss)** | Elm-architecture TUI framework (Go). | Great developer ergonomics, good ecosystem, single static binary. | Larger framework/runtime surface than needed for one screenful app; Go binary/runtime overhead is usually higher than a small Rust `-Oz` binary; styling is component-oriented rather than direct cell painting. |
| **Python + Textual** | Rich TUI framework (Python). | Very expressive, beautiful widgets, fast to prototype. | Requires Python runtime + package environment; much heavier install/runtime footprint; not a small native CLI binary. |
| **TypeScript/Bun + OpenTUI** | TS TUI framework with Zig native core (Bun). | Modern API, good styling, promising performance. | Requires Bun runtime; package has native platform packages; distribution/install is heavier than one native binary. |

## Evidence (primary sources)

Ratatui:
- Ratatui site describes it as a Rust crate for cooking up terminal user interfaces and shows the immediate-render model. https://ratatui.rs/
- Crates.io: `ratatui` `0.30.2` (released 2026-02-05), MIT, no default runtime; modular crates (`ratatui-core`, `ratatui-widgets`, `ratatui-crossterm`). https://crates.io/crates/ratatui
- Ratatui GitHub releases show active maintenance and `0.30.2`. https://github.com/ratatui/ratatui/releases
- Ratatui FAQ/docs: immediate rendering, backend-agnostic, no built-in event loop required (we control the loop). https://ratatui.rs/faq/ / https://ratatui.rs/concepts/rendering/

Bubble Tea:
- Bubble Tea repo: Go TUI framework based on Elm architecture; current stable line v1, v2 in beta at time of check. https://github.com/charmbracelet/bubbletea
- Charm ecosystem requires Go runtime for development and produces Go binaries.

Textual:
- Textual docs/PyPI: Python framework (`textual` 8.2.8 at time of check), async app framework with rich widgets; installs Python deps. https://textual.textualize.io/ / https://pypi.org/project/textual/

OpenTUI:
- OpenTUI repo/package: TypeScript library with native Zig core; `@opentui/core` `0.9.19`, requires Bun/Zig toolchain context and ships native platform packages. https://github.com/anomalyco/opentui / https://www.npmjs.com/package/@opentui/core

## Decision

**Chosen: Rust + Ratatui `0.30.2` + Crossterm (`default-features = false`, `features = ["crossterm"]`).**

Why this is the lightest fit:
- **No runtime:** the user runs one native binary.
- **Small footprint:** release build (LTO, `opt-level = "z"`, 1 codegen unit, panic=abort, stripped) produced a **607,152 byte** (`~593 KiB`) ELF on x86_64 Linux.
- **Low memory:** measured peak RSS (VmHWM) in a 100x30 PTY was **~3.0 MiB**.
- **Fast startup:** `key --help` / `key --version` median ~**0.85 ms** on this machine (20 runs, warm cache).
- **Few runtime deps:** dynamically linked only to `linux-vdso`, `libgcc_s`, `libc`, `ld-linux` (no Python/Bun/Node/Electron/browser).
- **Direct control for beauty:** cell-level styling gives precise Monkeytype-like colors, caret, wrapped text, and charts without a heavy widget tree.

## Design choices for lightness

- No async runtime, no web view, no font/image assets at runtime.
- No config/CLI framework crates; hand-rolled arg parsing and tiny `key = value` config.
- No JSON/TOML dependency for history; append-only TSV.
- No word list file at runtime; compact built-in word/quote corpus.
- Render only when dirty (events/tick/resize) instead of a busy loop.
- Animation is limited to a cheap periodic home-screen redraw (100ms) and real-clock blink phase; no allocations-heavy effects.

## Measurement notes

Measured on Linux x86_64 (this development machine), Rust/Cargo 1.100.0, release profile:

```text
binary: 607152 bytes (stripped)
size:   text=575747 data=28000 bss=642
ldd:    linux-vdso, libgcc_s.so.1, libc.so.6, ld-linux-x86-64.so.2
help:   ~0.85 ms median (20 runs)
tui:    VmHWM ~3060 kB in 100x30 PTY
```

Numbers will vary by platform/toolchain; the important property is the shape: one small native binary with no runtime.
