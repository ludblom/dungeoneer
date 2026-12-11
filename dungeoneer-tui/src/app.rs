use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use color_eyre::eyre::eyre;
use color_eyre::Result;
use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::save;
use dungeoneer_types::character::Character;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::prelude::*;
use ratatui::widgets::Tabs;
use ratatui::DefaultTerminal;
use strum::IntoEnumIterator;

use crate::command::{CommandAction, CommandContext, CommandLine};
use crate::confirm::{answer, render_confirm, Answer};
use crate::tabs::description;
use crate::tabs::inventory::InventoryTab;
use crate::tabs::overview::OverviewTab;
use crate::tabs::resources::ResourcesTab;
use crate::tabs::spells::SpellsTab;
use crate::tabs::weapons::WeaponsTab;
use crate::tabs::SelectedTab;

/// How often unsaved changes are written to the save file.
const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(5);

pub struct App {
    state: AppState,
    selected_tab: SelectedTab,
    catalog: Catalog,
    character: Character,
    overview_tab: OverviewTab,
    weapons_tab: WeaponsTab,
    spells_tab: SpellsTab,
    resources_tab: ResourcesTab,
    inventory_tab: InventoryTab,
    command_line: CommandLine,
    autosave: Autosave,
    /// Showing "Sure you want to quit? y/N".
    confirm_quit: bool,
}

/// Keeps track of what is on disk, so we only save when something changed.
struct Autosave {
    path: PathBuf,
    /// The character as it was last written to (or read from) the save file.
    saved: Character,
    last_check: Instant,
    error: Option<String>,
    /// Show "Changes saved." until the next key press.
    show_saved: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum AppState {
    #[default]
    Running,
    Quitting,
}

impl App {
    pub fn new(catalog: Catalog, character: Character, save_path: PathBuf) -> App {
        App {
            state: AppState::Running,
            selected_tab: SelectedTab::default(),
            overview_tab: OverviewTab::default(),
            weapons_tab: WeaponsTab::default(),
            spells_tab: SpellsTab::default(),
            resources_tab: ResourcesTab::default(),
            inventory_tab: InventoryTab::new(&character.inventory),
            command_line: CommandLine::default(),
            catalog,
            autosave: Autosave {
                path: save_path,
                saved: character.clone(),
                last_check: Instant::now(),
                error: None,
                show_saved: false,
            },
            character,
            confirm_quit: false,
        }
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while self.state == AppState::Running {
            terminal.draw(|frame| {
                if let Some(cursor) = self.render(frame.area(), frame.buffer_mut()) {
                    frame.set_cursor_position(cursor);
                }
            })?;

            // Wait for a key, but at most until the next autosave check
            // or until a message should disappear.
            let mut timeout = AUTOSAVE_INTERVAL.saturating_sub(self.autosave.last_check.elapsed());
            if let Some(time_left) = self.message_time_left() {
                timeout = timeout.min(time_left);
            }
            if event::poll(timeout)? {
                self.handle_events()?;
            }
            self.clear_expired_messages();

            if self.autosave.last_check.elapsed() >= AUTOSAVE_INTERVAL {
                self.autosave.show_saved = self.save_if_changed();
                self.autosave.last_check = Instant::now();
            }
        }

        // Don't lose the last few seconds of changes when quitting.
        self.save_if_changed();
        match self.autosave.error {
            Some(e) => Err(eyre!(
                "could not save {}: {e}",
                self.autosave.path.display()
            )),
            None => Ok(()),
        }
    }

    /// Returns true if something was saved.
    fn save_if_changed(&mut self) -> bool {
        if self.character == self.autosave.saved {
            return false;
        }
        match save::save(&self.autosave.path, &self.character) {
            Ok(()) => {
                self.autosave.saved = self.character.clone();
                self.autosave.error = None;
                true
            }
            Err(e) => {
                self.autosave.error = Some(e.to_string());
                false
            }
        }
    }

    fn handle_events(&mut self) -> Result<(), io::Error> {
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                self.handle_key(key);
            }
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) {
        self.autosave.show_saved = false;

        if self.confirm_quit {
            match answer(key) {
                Answer::Yes => self.quit(),
                Answer::No => self.confirm_quit = false,
                Answer::Waiting => {}
            }
            return;
        }

        if self.command_line.is_active() {
            let mut context = CommandContext {
                catalog: &self.catalog,
                character: &mut self.character,
            };
            if let Some(CommandAction::Quit) = self.command_line.handle_key(key, &mut context) {
                self.confirm_quit = true;
            }
            return;
        }

        if self.selected_tab == SelectedTab::Overview
            && self
                .overview_tab
                .handle_key(key, &self.catalog, &mut self.character)
        {
            return;
        }

        if self.selected_tab == SelectedTab::Weapons && self.weapons_tab.handle_key(key) {
            return;
        }

        if self.selected_tab == SelectedTab::Spells
            && self
                .spells_tab
                .handle_key(key, &self.catalog, &mut self.character)
        {
            return;
        }

        if self.selected_tab == SelectedTab::Resources
            && self
                .resources_tab
                .handle_key(key, &self.catalog, &mut self.character)
        {
            return;
        }

        if self.selected_tab == SelectedTab::Inventory
            && self.inventory_tab.handle_key(
                key,
                &self.catalog.items,
                &mut self.character.inventory,
            )
        {
            return;
        }

        use KeyCode::*;
        match key.code {
            Char('l') | Right => self.next_tab(),
            Char('h') | Left => self.previous_tab(),
            Char('q') | Esc => self.confirm_quit = true,
            Char(':') => self.command_line.open(),
            Char('1') => self.tab_n(0),
            Char('2') => self.tab_n(1),
            Char('3') => self.tab_n(2),
            Char('4') => self.tab_n(3),
            Char('5') => self.tab_n(4),
            Char('6') => self.tab_n(5),
            _ => {}
        }
    }

    pub fn next_tab(&mut self) {
        self.selected_tab = self.selected_tab.next();
    }

    pub fn previous_tab(&mut self) {
        self.selected_tab = self.selected_tab.previous();
    }

    pub fn tab_n(&mut self, tab: u8) {
        self.selected_tab = self.selected_tab.switch_to_tab_n(tab);
    }

    /// The time until the first message on screen should disappear.
    fn message_time_left(&self) -> Option<Duration> {
        [
            self.command_line.message_time_left(),
            self.overview_tab.message.time_left(),
            self.spells_tab.message.time_left(),
            self.resources_tab.message.time_left(),
            self.inventory_tab.message.time_left(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn clear_expired_messages(&mut self) {
        self.command_line.clear_expired_message();
        self.overview_tab.message.clear_expired();
        self.spells_tab.message.clear_expired();
        self.resources_tab.message.clear_expired();
        self.inventory_tab.message.clear_expired();
    }

    pub fn quit(&mut self) {
        self.state = AppState::Quitting;
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) -> Option<Position> {
        use Constraint::*;
        let vertical = Layout::vertical([Length(1), Min(0), Length(1)]);
        let [header_area, inner_area, command_area] = vertical.areas(area);

        let horizontal = Layout::horizontal([Min(0), Length(20)]);
        let [tabs_area, title_area] = horizontal.areas(header_area);

        self.render_title(title_area, buf);
        self.render_tabs(tabs_area, buf);
        match self.selected_tab {
            SelectedTab::Overview => {
                self.overview_tab
                    .render(inner_area, buf, &self.catalog, &self.character)
            }
            SelectedTab::Weapons => {
                self.weapons_tab
                    .render(inner_area, buf, &self.catalog, &self.character)
            }
            SelectedTab::Spells => {
                self.spells_tab
                    .render(inner_area, buf, &self.catalog, &self.character)
            }
            SelectedTab::Resources => {
                self.resources_tab
                    .render(inner_area, buf, &self.catalog, &self.character)
            }
            SelectedTab::Inventory => self.inventory_tab.render(
                inner_area,
                buf,
                &self.catalog.items,
                &self.character.inventory,
                &self.character.wallet,
            ),
            SelectedTab::Description => {
                description::render(inner_area, buf, &self.catalog, &self.character)
            }
        }
        self.render_saved_notice(command_area, buf);
        let cursor = self.command_line.render(command_area, inner_area, buf);
        if self.confirm_quit {
            render_confirm(" Quit ", "Sure you want to quit? y/N", inner_area, buf);
        }
        cursor
    }

    /// Draws "Changes saved." in the bottom right corner, next to the command line.
    fn render_saved_notice(&self, area: Rect, buf: &mut Buffer) {
        if !self.autosave.show_saved {
            return;
        }
        let text = " Changes saved. ";
        let width = (text.len() as u16).min(area.width);
        let notice_area = Rect {
            x: area.right() - width,
            y: area.bottom().saturating_sub(1),
            width,
            height: area.height.min(1),
        };
        Line::from(text).green().render(notice_area, buf);
    }

    fn render_title(&self, area: Rect, buf: &mut Buffer) {
        if self.autosave.error.is_some() {
            "Save failed!".bold().red().render(area, buf);
        } else {
            "Dungeoneer".bold().render(area, buf);
        }
    }

    fn render_tabs(&self, area: Rect, buf: &mut Buffer) {
        let titles = SelectedTab::iter().map(|tab| tab.title());
        let highlight_style = (Color::default(), self.selected_tab.palette().c700);
        let selected_tab_index = self.selected_tab as usize;
        Tabs::new(titles)
            .highlight_style(highlight_style)
            .select(selected_tab_index)
            .padding("", "")
            .divider(" ")
            .render(area, buf);
    }
}
