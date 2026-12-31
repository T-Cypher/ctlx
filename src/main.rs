mod app;
mod config;
mod history;
mod modules;
mod runner;
mod safety;
mod ui;

use anyhow::Result;
use app::App;
use clap::Parser;
use config::{AppConfig, Cli};
use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use safety::ActionSpec;
use std::io::{self, Write};
use std::process::Command;
use std::time::Duration;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = AppConfig::from(cli);

    // Ensure terminal state is always restored if anything panics.
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        original_hook(info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(config);
    let run_result = run_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    run_result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> Result<()> {
    loop {
        app.drain_results();
        terminal.draw(|frame| ui::render(frame, app))?;

        if let Some(action) = app.pending_sudo.take() {
            let sudo_result = run_elevated_interactive(terminal, &action)?;
            app.finish_sudo(&action, sudo_result);
            continue;
        }

        if event::poll(Duration::from_millis(100))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.handle_key(key);
        }

        if app.should_quit {
            break;
        }
    }
    Ok(())
}

/// Suspend the TUI cleanly so `sudo` can prompt for a password in a normal terminal.
fn run_elevated_interactive(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    action: &ActionSpec,
) -> Result<Result<Option<i32>, String>> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    println!("[ctlx] Running elevated command: sudo {}", action.preview_command());
    let _ = io::stdout().flush();

    let status = Command::new("sudo")
        .arg(&action.program)
        .args(&action.args)
        .status();

    let outcome = match status {
        Ok(s) => Ok(s.code()),
        Err(e) => Err(e.to_string()),
    };

    print!("\n[ctlx] Press Enter to return to TUI...");
    let _ = io::stdout().flush();
    let mut dummy = String::new();
    let _ = io::stdin().read_line(&mut dummy);

    enable_raw_mode()?;
    execute!(terminal.backend_mut(), EnterAlternateScreen)?;
    terminal.hide_cursor()?;
    terminal.clear()?;

    Ok(outcome)
}
