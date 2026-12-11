mod app;
mod command;
mod confirm;
mod message;
mod select;
mod tabs;

use color_eyre::eyre::{eyre, WrapErr};
use color_eyre::{config::HookBuilder, Result};
use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::save;
use ratatui::crossterm::{
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use ratatui::prelude::*;
use ratatui::DefaultTerminal;
use std::io::stdout;

use crate::app::App;
use crate::select::CharacterSelect;

fn main() -> Result<()> {
    init_error_hooks()?;
    let catalog = Catalog::load()?;

    let dir = save::characters_dir().ok_or_else(|| eyre!("could not find a documents folder"))?;
    let characters = save::list_characters(&dir)
        .wrap_err_with(|| format!("could not open the characters folder {}", dir.display()))?;

    let mut terminal = init_terminal()?;
    let picked = CharacterSelect::new(dir, characters).run(&mut terminal, &catalog.races)?;
    if let Some((path, character)) = picked {
        App::new(catalog, character, path).run(&mut terminal)?;
    }
    restore_terminal()?;
    Ok(())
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
