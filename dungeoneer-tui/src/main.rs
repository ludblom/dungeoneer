mod app;
mod tabs;

use color_eyre::eyre::{eyre, WrapErr};
use color_eyre::{config::HookBuilder, Result};
use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::save;
use dungeoneer_types::character::Character;
use ratatui::crossterm::{
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::prelude::*;
use ratatui::DefaultTerminal;
use std::fs;
use std::io::stdout;
use std::path::PathBuf;

use crate::app::App;

fn main() -> Result<()> {
    init_error_hooks()?;
    let catalog = Catalog::load()?;
    let (path, character) = load_character()?;
    let mut terminal = init_terminal()?;
    App::new(catalog, character, path).run(&mut terminal)?;
    restore_terminal()?;
    Ok(())
}

/// Loads the first character save (alphabetically) in the characters folder.
/// Temporary: this will be replaced by a character select screen.
fn load_character() -> Result<(PathBuf, Character)> {
    let dir = save::characters_dir().ok_or_else(|| eyre!("could not find a documents folder"))?;
    let entries = fs::read_dir(&dir)
        .wrap_err_with(|| format!("could not open the characters folder {}", dir.display()))?;

    let mut saves = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            saves.push(path);
        }
    }
    saves.sort();

    let path = saves
        .into_iter()
        .next()
        .ok_or_else(|| eyre!("no character save files (*.json) in {}", dir.display()))?;
    let character =
        save::load(&path).wrap_err_with(|| format!("could not load {}", path.display()))?;
    Ok((path, character))
}

fn init_error_hooks() -> color_eyre::Result<()> {
    let (panic, error) = HookBuilder::default().into_hooks();
    let panic = panic.into_panic_hook();
    let error = error.into_eyre_hook();
    color_eyre::eyre::set_hook(Box::new(move |e| {
        let _ = restore_terminal();
        error(e)
    }))?;
    std::panic::set_hook(Box::new(move |info| {
        let _ = restore_terminal();
        panic(info)
    }));
    Ok(())
}

fn init_terminal() -> color_eyre::Result<DefaultTerminal> {
    enable_raw_mode()?;
    stdout().execute(EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout());
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

fn restore_terminal() -> color_eyre::Result<()> {
    disable_raw_mode()?;
    stdout().execute(LeaveAlternateScreen)?;
    Ok(())
}
