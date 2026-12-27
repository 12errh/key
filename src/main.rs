//! `key` — a tiny, beautiful typing trainer for the terminal.

use std::env;
use std::io::{self, IsTerminal};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};

use key::app::App;
use key::cli::{self, Cli};
use key::config::{Config, Paths};
use key::content::Rng;
use key::history::History;
use key::ui;

/// How often the event loop wakes while a timed test is running. The clock
/// label only changes once a second, so redraws stay rare even though the
/// countdown is checked ten times a second.
const TICK_INTERVAL: Duration = Duration::from_millis(100);
/// With nothing counting down there is no reason to wake up often.
const IDLE_INTERVAL: Duration = Duration::from_secs(3600);

fn main() -> ExitCode {
    match real_main() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("key: {message}");
            ExitCode::from(1)
        }
    }
}

fn real_main() -> Result<ExitCode, String> {
    let mut args = Vec::new();
    for arg in env::args_os().skip(1) {
        match arg.into_string() {
            Ok(value) => args.push(value),
            Err(_) => {
                eprintln!("key: arguments must be valid UTF-8");
                eprintln!("Try 'key --help'.");
                return Ok(ExitCode::from(2));
            }
        }
    }

    let cli = match cli::parse(&args) {
        Ok(cli) => cli,
        Err(err) => {
            eprintln!("key: {err}");
            eprintln!("Try 'key --help'.");
            return Ok(ExitCode::from(2));
        }
    };

    if cli.help {
        print!("{}", cli::help_text());
        return Ok(ExitCode::SUCCESS);
    }
    if cli.version {
        println!("{}", cli::version_text());
        return Ok(ExitCode::SUCCESS);
    }
    if cli.themes {
        // `--themes` colour is decorative, so honour NO_COLOR; the TUI keeps
        // its palette because colour carries meaning there.
        let color = io::stdout().is_terminal()
            && env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
        print!("{}", cli::themes_text(color));
        return Ok(ExitCode::SUCCESS);
    }

    run(cli)?;
    Ok(ExitCode::SUCCESS)
}

/// Load state, take over the terminal, run the event loop and restore it.
fn run(cli: Cli) -> Result<(), String> {
    let paths = Paths::from_env();
    // Config and history are always read, even with --no-save.
    let mut config = Config::load(&paths.config);
    cli.apply(&mut config);
    let history = History::load(&paths.history);
    let mut app = App::new(config, history, paths, !cli.no_save, Rng::from_entropy());

    // Colour is functional in this interface: it separates correct from
    // mistyped letters and shows which option is active. Keep the themed
    // palette alive even if the surrounding shell exports NO_COLOR.
    ratatui::crossterm::style::Colored::set_ansi_color_disabled(false);

    let mut terminal =
        ratatui::try_init().map_err(|err| format!("cannot start terminal: {err}"))?;
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result.map_err(|err| format!("terminal error: {err}"))
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<()> {
    loop {
        let now = Instant::now();
        app.tick(now);
        if app.dirty {
            terminal.draw(|frame| ui::draw(frame.buffer_mut(), app, now))?;
            app.dirty = false;
        }
        if app.should_quit {
            return Ok(());
        }

        let wait = if app.needs_tick() {
            TICK_INTERVAL
        } else {
            IDLE_INTERVAL
        };
        if event::poll(wait)? {
            dispatch(app, event::read()?);
            // Drain anything else that is already queued before redrawing so
            // fast typing never falls behind a burst of key events.
            while event::poll(Duration::ZERO)? {
                dispatch(app, event::read()?);
            }
        }
    }
}

fn dispatch(app: &mut App, event: Event) {
    match event {
        Event::Key(key) => app.handle_key(key, Instant::now()),
        Event::Resize(_, _) => app.dirty = true,
        _ => {}
    }
}
