# Contributing

Thanks for your interest in improving `key`.

## Development

```bash
cargo run
cargo test
cargo fmt
cargo clippy --all-targets
```

## Guidelines

- Keep the app lightweight (small binary, minimal dependencies).
- Preserve the simple keyboard-first UX.
- Add/update tests for behavior changes.
- Run `cargo fmt` and `cargo test` before opening a PR.

## Reporting bugs

Please include:

- your OS and terminal
- the `key` version (`key --version`)
- steps to reproduce
- expected vs actual behavior
