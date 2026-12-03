use std::io;

use color_eyre::Result;
use dungeoneer_api::catalog::{Catalog, ItemCatalog};
use dungeoneer_api::inventory::{add_item, set_equipped, InventoryError};
use dungeoneer_types::inventory::Inventory;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind};
use ratatui::prelude::*;
use ratatui::widgets::Tabs;
use ratatui::DefaultTerminal;
use strum::IntoEnumIterator;

use crate::tabs::inventory::InventoryTab;
use crate::tabs::SelectedTab;

pub struct App {
    state: AppState,
    selected_tab: SelectedTab,
    catalog: Catalog,
    inventory: Inventory,
    inventory_tab: InventoryTab,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum AppState {
    #[default]
    Running,
    Quitting,
}

impl App {
    pub fn new(catalog: Catalog, inventory: Inventory) -> App {
        App {
            state: AppState::Running,
            selected_tab: SelectedTab::default(),
            inventory_tab: InventoryTab::new(&inventory),
            catalog,
            inventory,
        }
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while self.state == AppState::Running {
            terminal.draw(|frame| self.render(frame.area(), frame.buffer_mut()))?;
            self.handle_events()?;
        }
        Ok(())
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
        if self.selected_tab == SelectedTab::Inventory
            && self
                .inventory_tab
                .handle_key(key, &self.catalog.items, &mut self.inventory)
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
            SelectedTab::Inventory => {
                self.inventory_tab
                    .render(inner_area, buf, &self.catalog.items, &self.inventory)
            }
            tab => tab.render(inner_area, buf),
        }
    }

    fn render_title(&self, area: Rect, buf: &mut Buffer) {
        "Dungeoneer".bold().render(area, buf);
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

pub fn starter_inventory(items: &ItemCatalog) -> Result<Inventory, InventoryError> {
    let mut inventory = Inventory::default();
    for (index, quantity) in [
        ("chain-mail", 1),
        ("shield", 1),
        ("longsword", 1),
        ("dagger", 2),
        ("potion-of-healing-common", 3),
        ("backpack", 1),
        ("rope-hempen-50-feet", 1),
        ("torch", 5),
        ("rations-1-day", 5),
    ] {
        add_item(&mut inventory, items, index, quantity)?;
    }
    for index in ["chain-mail", "shield", "longsword"] {
        set_equipped(&mut inventory, items, index, true)?;
    }
    Ok(inventory)
}
