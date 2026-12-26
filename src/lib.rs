//! key — a tiny, beautiful typing trainer for the terminal.
//!
//! The crate is split into a small set of focused modules:
//! - [`content`]: words, quotes and test generation
//! - [`engine`]: typing state, timing and metrics
//! - [`config`] and [`history`]: pure-std persistence
//! - [`themes`]: curated truecolor palettes
//! - [`app`]: keyboard-driven state machine
//! - [`cli`]: command-line flags, help and informational output
//! - [`ui`]: direct-to-buffer Ratatui rendering

pub mod app;
pub mod cli;
pub mod config;
pub mod content;
pub mod engine;
pub mod history;
pub mod themes;
pub mod ui;
