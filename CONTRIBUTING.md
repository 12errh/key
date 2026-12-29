# Contributing

Thanks for your interest in improving `key`.

## Development

```bash
cargo run
cargo fmt --all
cargo test --all
cargo clippy --all-targets --locked -- -D warnings
```

Minimum supported Rust version is 1.88 (edition 2024).

## Guidelines

- Keep the app lightweight (small binary, minimal dependencies — `ratatui` is
  the only runtime dependency).
- Preserve the simple keyboard-first UX and the 60x20 minimum terminal size.
- Keep `llms.txt` and `llm.txt` byte-identical when either changes.
- Add/update tests for behavior changes. Unit tests live next to the code;
  CLI, persistence, custom-text, and rendering integration tests live in
  `tests/`.
- Run formatting, tests, and clippy with `-D warnings` before opening a PR.
- User-visible changes should be noted in `CHANGELOG.md`.

## Reporting bugs

Please include:

- your OS and terminal (including whether it supports truecolor)
- the `key` version (`key --version`)
- steps to reproduce
- expected vs actual behavior
