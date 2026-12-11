use core::time::Duration;
use std::{fs::OpenOptions, io, path::PathBuf};

use commander_tournament_tui::TuiApp;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event},
    execute,
};

struct TerminalGuard;

impl TerminalGuard {
    fn init() -> ratatui::DefaultTerminal {
        let original_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = execute!(io::stdout(), DisableMouseCapture);
            ratatui::restore();
            original_hook(info);
        }));

        let terminal = ratatui::init();
        let _ = execute!(io::stdout(), EnableMouseCapture);
        terminal
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        ratatui::restore();
    }
}

fn init_logging() {
    let Ok(log_path) = std::env::var("COMMANDER_TUI_LOG") else {
        return;
    };
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(log_path) {
        env_logger::Builder::from_default_env()
            .target(env_logger::Target::Pipe(Box::new(file)))
            .init();
    }
}

fn parse_cli_arg() -> Result<Option<PathBuf>, bool> {
    let mut args = std::env::args_os().skip(1);
    let Some(first) = args.next() else {
        return Ok(None);
    };
    if first == "-h" || first == "--help" {
        return Err(true);
    }
    Ok(Some(PathBuf::from(first)))
}

fn main() -> anyhow::Result<()> {
    let Ok(initial_file) = parse_cli_arg() else {
        println!(
            "Usage: commander-tournament-tui [TOURNAMENT_FILE]\n\n\
             Options:\n  -h, --help    Print help\n\n\
             Supports .ron, .json, and .toml tournament files."
        );
        return Ok(());
    };

    init_logging();

    let mut terminal = TerminalGuard::init();
    let _guard = TerminalGuard;
    let mut app = TuiApp::boot(initial_file);

    while !app.should_quit() {
        terminal.draw(|frame| app.render(frame))?;

        if event::poll(Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(key) => app.handle_key(key),
                Event::Mouse(mouse) => app.handle_mouse(mouse),
                _ => {}
            }
        }
    }

    Ok(())
}
