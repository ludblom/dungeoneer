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

use crate::tabs::inventory::InventoryTab;
use crate::tabs::overview::OverviewTab;
use crate::tabs::SelectedTab;

/// How often unsaved changes are written to the save file.
const AUTOSAVE_INTERVAL: Duration = Duration::from_secs(5);

pub struct App {
    state: AppState,
    selected_tab: SelectedTab,
    catalog: Catalog,
    character: Character,
    overview_tab: OverviewTab,
    inventory_tab: InventoryTab,
    autosave: Autosave,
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
            inventory_tab: InventoryTab::new(&character.inventory),
            catalog,
            autosave: Autosave {
                path: save_path,
                saved: character.clone(),
                last_check: Instant::now(),
                error: None,
                show_saved: false,
            },
            character,
        }
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while self.state == AppState::Running {
            terminal.draw(|frame| self.render(frame.area(), frame.buffer_mut()))?;

            // Wait for a key, but at most until the next autosave check.
            let timeout = AUTOSAVE_INTERVAL.saturating_sub(self.autosave.last_check.elapsed());
            if event::poll(timeout)? {
                self.handle_events()?;
            }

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

        if self.selected_tab == SelectedTab::Overview
            && self
                .overview_tab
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
            Char('q') | Esc => self.quit(),
            Char('1') => self.tab_n(0),
            Char('2') => self.tab_n(1),
            Char('3') => self.tab_n(2),
            Char('4') => self.tab_n(3),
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
        if tab <= 3 {
            self.selected_tab = self.selected_tab.switch_to_tab_n(tab);
        }
    }

    pub fn quit(&mut self) {
        self.state = AppState::Quitting;
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        use Constraint::*;
        let vertical = Layout::vertical([Length(1), Min(0)]);
        let [header_area, inner_area] = vertical.areas(area);

        let horizontal = Layout::horizontal([Min(0), Length(20)]);
        let [tabs_area, title_area] = horizontal.areas(header_area);

        self.render_title(title_area, buf);
        self.render_tabs(tabs_area, buf);
        match self.selected_tab {
            SelectedTab::Overview => {
                self.overview_tab
                    .render(inner_area, buf, &self.catalog, &self.character)
            }
            SelectedTab::Inventory => self.inventory_tab.render(
                inner_area,
                buf,
                &self.catalog.items,
                &self.character.inventory,
            ),
            tab => tab.render(inner_area, buf),
        }
        self.render_saved_notice(inner_area, buf);
    }

    /// Draws "Changes saved." in the bottom right corner, on top of the tab.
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
