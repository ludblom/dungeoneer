pub mod description;
pub mod inventory;
pub mod overview;
pub mod resources;
pub mod spells;
pub mod weapons;

use ratatui::{prelude::*, style::palette::tailwind};
use strum::{Display, EnumIter, FromRepr};

#[derive(Default, Clone, Copy, PartialEq, Eq, Display, FromRepr, EnumIter)]
pub enum SelectedTab {
    #[default]
    #[strum(to_string = "Overview")]
    Overview,
    #[strum(to_string = "Weapons")]
    Weapons,
    #[strum(to_string = "Spells")]
    Spells,
    #[strum(to_string = "Resources")]
    Resources,
    #[strum(to_string = "Inventory")]
    Inventory,
    #[strum(to_string = "Description")]
    Description,
}

impl SelectedTab {
    pub fn previous(&self) -> Self {
        let current_index: usize = *self as usize;
        let previous_index = current_index.saturating_sub(1);
        Self::from_repr(previous_index).unwrap_or(*self)
    }

    pub fn next(&self) -> Self {
        let current_index = *self as usize;
        let next_index = current_index.saturating_add(1);
        Self::from_repr(next_index).unwrap_or(*self)
    }

    pub fn switch_to_tab_n(&self, tab: u8) -> Self {
        Self::from_repr(tab.into()).unwrap_or(*self)
    }

    pub fn title(&self) -> Line<'static> {
        let number = *self as usize + 1;
        Line::from(vec![
            format!("  {number} ").fg(tailwind::NEUTRAL.c500),
            format!("{self}  ").fg(tailwind::SLATE.c200),
        ])
        .bg(self.palette().c900)
    }

    pub fn palette(&self) -> tailwind::Palette {
        match self {
            SelectedTab::Overview => tailwind::NEUTRAL,
            SelectedTab::Weapons => tailwind::NEUTRAL,
            SelectedTab::Spells => tailwind::NEUTRAL,
            SelectedTab::Resources => tailwind::NEUTRAL,
            SelectedTab::Inventory => tailwind::NEUTRAL,
            SelectedTab::Description => tailwind::NEUTRAL,
        }
    }
}
