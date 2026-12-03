use std::path::{Path, PathBuf};

use color_eyre::Result;
use dungeoneer_api::catalog::RaceCatalog;
use dungeoneer_api::save::CharacterFile;
use dungeoneer_types::character::Character;
use dungeoneer_types::race::RaceSelection;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

const HELP: &str = "j/k move · Enter select · q quit";

/// The start screen: pick which saved character to play.
pub struct CharacterSelect {
    dir: PathBuf,
    characters: Vec<CharacterFile>,
    table_state: TableState,
}

impl CharacterSelect {
    pub fn new(dir: PathBuf, characters: Vec<CharacterFile>) -> CharacterSelect {
        // Start on the first save that actually loaded.
        let first = characters.iter().position(|(_, c)| c.is_ok());
        CharacterSelect {
            dir,
            characters,
            table_state: TableState::default().with_selected(first),
        }
    }

    /// Shows the screen until the user picks a character (returns its save
    /// path and the character) or quits (returns `None`).
    pub fn run(
        mut self,
        terminal: &mut DefaultTerminal,
        races: &RaceCatalog,
    ) -> Result<Option<(PathBuf, Character)>> {
        loop {
            terminal.draw(|frame| self.render(frame.area(), frame.buffer_mut(), races))?;

            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
                KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
                KeyCode::Enter => {
                    if let Some(picked) = self.take_selected() {
                        return Ok(Some(picked));
                    }
                }
                KeyCode::Char('q') | KeyCode::Esc => return Ok(None),
                _ => {}
            }
        }
    }

    /// Moves to the next loadable save in the given direction, skipping
    /// broken files.
    fn move_selection(&mut self, step: isize) {
        let Some(mut row) = self.table_state.selected() else {
            return;
        };
        loop {
            let next = row as isize + step;
            if next < 0 || next >= self.characters.len() as isize {
                return;
            }
            row = next as usize;
            if self.characters[row].1.is_ok() {
                self.table_state.select(Some(row));
                return;
            }
        }
    }

    fn take_selected(&mut self) -> Option<(PathBuf, Character)> {
        let row = self.table_state.selected()?;
        let (path, character) = self.characters.swap_remove(row);
        character.ok().map(|c| (path, c))
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, races: &RaceCatalog) {
        use Constraint::*;
        let [header_area, list_area, help_area] =
            Layout::vertical([Length(1), Min(0), Length(1)]).areas(area);

        "Dungeoneer".bold().render(header_area, buf);
        Line::from(format!(" {HELP}")).dim().render(help_area, buf);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_set(symbols::border::PLAIN)
            .padding(Padding::horizontal(1))
            .border_style(tailwind::NEUTRAL.c700)
            .title(" Choose a character ");

        if self.characters.is_empty() {
            Paragraph::new(format!(
                "No characters found in {}\n\nAdd a save file (*.json) there and start again.",
                self.dir.display()
            ))
            .block(block)
            .render(list_area, buf);
            return;
        }

        let header = Row::new(["NAME", "RACE", "FILE"].map(Cell::from))
            .bold()
            .fg(tailwind::SLATE.c400);

        let rows = self.characters.iter().map(|(path, character)| {
            let file = file_name(path);
            match character {
                Ok(c) => Row::new([c.name.clone(), race_name(&c.race, races), file]),
                Err(e) => Row::new(["Could not load".to_string(), e.to_string(), file])
                    .fg(tailwind::RED.c400),
            }
        });

        let table = Table::new(rows, [Fill(1), Fill(1), Fill(1)])
            .header(header)
            .block(block)
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");

        StatefulWidget::render(table, list_area, buf, &mut self.table_state);
    }
}

/// "Hill Dwarf" if there is a subrace, otherwise "Dwarf". Unknown
/// (e.g. homebrew) indexes are shown as they are.
fn race_name(selection: &RaceSelection, races: &RaceCatalog) -> String {
    if let Some(index) = &selection.subrace {
        return races
            .subrace(index)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| index.clone());
    }
    races
        .race(&selection.race)
        .map(|r| r.name.clone())
        .unwrap_or_else(|| selection.race.clone())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
