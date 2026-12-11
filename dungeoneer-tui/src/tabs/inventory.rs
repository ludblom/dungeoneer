use dungeoneer_api::catalog::ItemCatalog;
use dungeoneer_api::character::inventory::{
    add_item, attuned_items, is_active, is_equippable, remove_item, requires_attunement,
    set_attuned, set_base_item, set_equipped, total_weight, InventoryError, MAX_ATTUNED,
};
use dungeoneer_api::equipment::weapons::{base_weapon, base_weapon_choices};
use dungeoneer_types::character::inventory::{Inventory, InventoryEntry};
use dungeoneer_types::character::money::{CoinUnit, Wallet};
use dungeoneer_types::equipment::armor::{ArmorCategory, ArmorStats};
use dungeoneer_types::equipment::item::Cost;
use dungeoneer_types::equipment::item::{Item, ItemKind};
use dungeoneer_types::equipment::magic_items::{MagicItemStats, RarityLevel};
use dungeoneer_types::equipment::weapons::BaseWeapon;
use dungeoneer_types::equipment::weapons::{WeaponCategory, WeaponRange, WeaponStats};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::confirm::{answer, render_confirm, Answer};
use crate::message::TimedMessage;

const HELP: &str =
    "j/k move · e equip · t attune · +/- qty · d remove · a add · : command · h/l tabs · q quit";
const POPUP_HELP: &str = "type to search · ↑/↓ move · Enter add · Esc close";
const BASE_POPUP_HELP: &str = "j/k move · Enter choose · Esc close";

pub struct InventoryTab {
    table_state: TableState,
    popup: Option<AddItemPopup>,
    base_popup: Option<BaseWeaponPopup>,
    pub(crate) message: TimedMessage,
    /// The item waiting for "Are you sure? y/N" before it is removed.
    confirm_remove: Option<String>,
}

struct BaseWeaponPopup {
    item: String,
    choices: Vec<String>,
    table_state: TableState,
}

struct AddItemPopup {
    query: String,
    results: Vec<String>,
    table_state: TableState,
}

impl InventoryTab {
    pub fn new(inventory: &Inventory) -> InventoryTab {
        let selected = if inventory.entries.is_empty() {
            None
        } else {
            Some(0)
        };
        InventoryTab {
            table_state: TableState::default().with_selected(selected),
            popup: None,
            base_popup: None,
            message: TimedMessage::default(),
            confirm_remove: None,
        }
    }

    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        items: &ItemCatalog,
        inventory: &mut Inventory,
    ) -> bool {
        self.message.clear();

        if let Some(index) = self.confirm_remove.take() {
            match answer(key) {
                Answer::Yes => self.remove_item(items, inventory, &index),
                Answer::No => {}
                Answer::Waiting => self.confirm_remove = Some(index),
            }
            return true;
        }

        if let Some(mut popup) = self.popup.take() {
            let keep_open = self.handle_popup_key(&mut popup, key, items, inventory);
            if keep_open {
                self.popup = Some(popup);
            }
            return true;
        }

        if let Some(mut popup) = self.base_popup.take() {
            if self.handle_base_popup_key(&mut popup, key, items, inventory) {
                self.base_popup = Some(popup);
            }
            return true;
        }

        use KeyCode::*;
        match key.code {
            Char('j') | Down => self.move_selection(inventory, 1),
            Char('k') | Up => self.move_selection(inventory, -1),
            Char('e') | Char(' ') => self.toggle_equipped(items, inventory),
            Char('t') => self.toggle_attuned(items, inventory),
            Char('+') | Char('=') => self.change_quantity(items, inventory, 1),
            Char('-') => self.change_quantity(items, inventory, -1),
            Char('d') => {
                self.confirm_remove = self.selected_entry(inventory).map(|e| e.item.clone());
            }
            Char('b') => self.open_base_popup(items, inventory),
            Char('a') => {
                let mut popup = AddItemPopup {
                    query: String::new(),
                    results: Vec::new(),
                    table_state: TableState::default(),
                };
                popup.update_results(items);
                self.popup = Some(popup);
            }
            _ => return false,
        }
        true
    }

    fn handle_popup_key(
        &mut self,
        popup: &mut AddItemPopup,
        key: KeyEvent,
        items: &ItemCatalog,
        inventory: &mut Inventory,
    ) -> bool {
        match key.code {
            KeyCode::Esc => return false,
            KeyCode::Enter => {
                if let Some(index) = popup.selected() {
                    match add_item(inventory, items, index, 1) {
                        Ok(()) => {
                            let row = inventory.entries.iter().position(|e| e.item == index);
                            self.table_state.select(row);
                            self.message
                                .show(format!("Added {}", item_name(items, index)));
                        }
                        Err(e) => self.message.show(error_message(items, &e)),
                    }
                }
                return false;
            }
            KeyCode::Down => popup.move_selection(1),
            KeyCode::Up => popup.move_selection(-1),
            KeyCode::Backspace => {
                popup.query.pop();
                popup.update_results(items);
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                popup.query.push(c);
                popup.update_results(items);
            }
            _ => {}
        }
        true
    }

    fn open_base_popup(&mut self, items: &ItemCatalog, inventory: &Inventory) {
        let Some(entry) = self.selected_entry(inventory) else {
            return;
        };
        let Some(item) = items.get(&entry.item) else {
            return;
        };
        let name = &item.base.name;
        match base_weapon(item) {
            None => self
                .message
                .show(format!("{name} has no base weapon to choose")),
            Some(BaseWeapon::Fixed(base)) => {
                self.message
                    .show(format!("{name} is always a {}", item_name(items, base)));
            }
            Some(_) => {
                let choices: Vec<String> = base_weapon_choices(item, items)
                    .iter()
                    .map(|choice| choice.base.index.clone())
                    .collect();
                let current = entry
                    .base_item
                    .as_ref()
                    .and_then(|base| choices.iter().position(|c| c == base));
                self.base_popup = Some(BaseWeaponPopup {
                    item: entry.item.clone(),
                    choices,
                    table_state: TableState::default().with_selected(current.or(Some(0))),
                });
            }
        }
    }

    fn handle_base_popup_key(
        &mut self,
        popup: &mut BaseWeaponPopup,
        key: KeyEvent,
        items: &ItemCatalog,
        inventory: &mut Inventory,
    ) -> bool {
        match key.code {
            KeyCode::Esc => return false,
            KeyCode::Enter => {
                let chosen = popup
                    .table_state
                    .selected()
                    .and_then(|row| popup.choices.get(row));
                if let Some(base) = chosen {
                    self.message
                        .show(match set_base_item(inventory, items, &popup.item, base) {
                            Ok(()) => format!(
                                "{} is now a {}",
                                item_name(items, &popup.item),
                                item_name(items, base)
                            ),
                            Err(e) => error_message(items, &e),
                        });
                }
                return false;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                let last = popup.choices.len().saturating_sub(1);
                let next = popup
                    .table_state
                    .selected()
                    .map_or(0, |r| (r + 1).min(last));
                popup.table_state.select(Some(next));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                let next = popup
                    .table_state
                    .selected()
                    .map_or(0, |r| r.saturating_sub(1));
                popup.table_state.select(Some(next));
            }
            _ => {}
        }
        true
    }

    fn selected_entry<'a>(&self, inventory: &'a Inventory) -> Option<&'a InventoryEntry> {
        self.table_state
            .selected()
            .and_then(|row| inventory.entries.get(row))
    }

    fn move_selection(&mut self, inventory: &Inventory, step: isize) {
        let len = inventory.entries.len();
        if len == 0 {
            self.table_state.select(None);
            return;
        }
        let current = self.table_state.selected().unwrap_or(0) as isize;
        let next = (current + step).clamp(0, len as isize - 1);
        self.table_state.select(Some(next as usize));
    }

    fn clamp_selection(&mut self, inventory: &Inventory) {
        let len = inventory.entries.len();
        match self.table_state.selected() {
            _ if len == 0 => self.table_state.select(None),
            Some(row) if row >= len => self.table_state.select(Some(len - 1)),
            None => self.table_state.select(Some(0)),
            _ => {}
        }
    }

    fn toggle_equipped(&mut self, items: &ItemCatalog, inventory: &mut Inventory) {
        let Some(entry) = self.selected_entry(inventory) else {
            return;
        };
        let (index, equipped) = (entry.item.clone(), entry.equipped);
        if let Err(e) = set_equipped(inventory, items, &index, !equipped) {
            self.message.show(error_message(items, &e));
        }
    }

    fn toggle_attuned(&mut self, items: &ItemCatalog, inventory: &mut Inventory) {
        let Some(entry) = self.selected_entry(inventory) else {
            return;
        };
        let (index, attuned, equipped) = (entry.item.clone(), entry.attuned, entry.equipped);
        let name = item_name(items, &index);
        self.message
            .show(match set_attuned(inventory, items, &index, !attuned) {
                Ok(()) if attuned => format!("No longer attuned to {name}"),
                Ok(()) if equipped => format!("Attuned to {name}"),
                Ok(()) => format!("Attuned to {name}, equip it (e) to use it"),
                Err(e) => error_message(items, &e),
            });
    }

    fn change_quantity(&mut self, items: &ItemCatalog, inventory: &mut Inventory, change: i32) {
        let Some(entry) = self.selected_entry(inventory) else {
            return;
        };
        let index = entry.item.clone();
        let result = if change > 0 {
            add_item(inventory, items, &index, 1)
        } else {
            remove_item(inventory, &index, 1)
        };
        if let Err(e) = result {
            self.message.show(error_message(items, &e));
        }
        self.clamp_selection(inventory);
    }

    fn remove_item(&mut self, items: &ItemCatalog, inventory: &mut Inventory, index: &str) {
        let Some(entry) = inventory.entries.iter().find(|e| e.item == index) else {
            return;
        };
        match remove_item(inventory, index, entry.quantity) {
            Ok(()) => self
                .message
                .show(format!("Removed {}", item_name(items, index))),
            Err(e) => self.message.show(error_message(items, &e)),
        }
        self.clamp_selection(inventory);
    }

    pub fn render(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        items: &ItemCatalog,
        inventory: &Inventory,
        wallet: &Wallet,
    ) {
        use Constraint::*;
        let [wallet_area, panels_area, carried_area, help_area] =
            Layout::vertical([Length(3), Min(0), Length(1), Length(1)]).areas(area);
        Paragraph::new(wallet_line(wallet))
            .block(tab_block(" Currency "))
            .render(wallet_area, buf);
        let [table_area, details_area] =
            Layout::horizontal([Percentage(60), Percentage(40)]).areas(panels_area);

        self.render_table(table_area, buf, items, inventory);

        let attuned = attuned_items(inventory);
        let attuned_names: Vec<String> = attuned
            .iter()
            .map(|entry| item_name(items, &entry.item))
            .collect();
        Line::from(vec![
            format!(
                " Carried: {}",
                format_weight(total_weight(inventory, items))
            )
            .bold(),
            "   Attuned ".bold(),
            format!("{}/{MAX_ATTUNED}", attuned.len()).bold(),
            if attuned_names.is_empty() {
                Span::default()
            } else {
                format!(": {}", attuned_names.join(", ")).into()
            },
        ])
        .render(carried_area, buf);

        match self.message.text() {
            Some(message) => Line::from(format!(" {message}"))
                .fg(tailwind::AMBER.c400)
                .render(help_area, buf),
            None => Line::from(format!(" {HELP}")).dim().render(help_area, buf),
        }

        let selected = self.selected_entry(inventory);
        render_details(details_area, buf, items, selected);

        if let Some(popup) = &mut self.popup {
            popup.render(area, buf, items);
        }
        if let Some(popup) = &mut self.base_popup {
            popup.render(area, buf, items);
        }
        if let Some(index) = &self.confirm_remove {
            let title = format!(" Remove {} ", item_name(items, index));
            render_confirm(&title, "Are you sure? y/N", area, buf);
        }
    }

    fn render_table(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        items: &ItemCatalog,
        inventory: &Inventory,
    ) {
        use Constraint::*;
        let header = Row::new(["EQ", "AT", "NAME", "QTY", "WEIGHT", "COST"].map(Cell::from))
            .bold()
            .fg(tailwind::SLATE.c400);

        let rows = inventory.entries.iter().map(|entry| {
            let item = items.get(&entry.item);
            let equipped = match item {
                _ if entry.equipped => "[x]",
                Some(item) if is_equippable(item) => "[ ]",
                _ => "",
            };
            let attuned = match item {
                _ if entry.attuned => "[x]",
                Some(item) if requires_attunement(item) => "[ ]",
                _ => "",
            };
            Row::new([
                Cell::from(equipped),
                Cell::from(attuned),
                Cell::from(item_name(items, &entry.item)),
                Cell::from(Line::from(entry.quantity.to_string()).alignment(Alignment::Right)),
                Cell::from(
                    Line::from(
                        item.and_then(|i| i.base.weight)
                            .map(format_weight)
                            .unwrap_or_else(|| "–".to_string()),
                    )
                    .alignment(Alignment::Right),
                ),
                Cell::from(
                    Line::from(
                        item.and_then(|i| i.base.cost)
                            .map(format_cost)
                            .unwrap_or_else(|| "–".to_string()),
                    )
                    .alignment(Alignment::Right),
                ),
            ])
        });

        let table = Table::new(
            rows,
            [
                Length(3),
                Length(3),
                Fill(1),
                Length(4),
                Length(7),
                Length(8),
            ],
        )
        .header(header)
        .block(tab_block(" Inventory "))
        .row_highlight_style(Style::new().reversed())
        .highlight_symbol("> ");

        StatefulWidget::render(table, area, buf, &mut self.table_state);
    }
}

impl AddItemPopup {
    fn update_results(&mut self, items: &ItemCatalog) {
        self.results = items
            .search(&self.query)
            .into_iter()
            .map(|item| item.base.index.clone())
            .collect();
        let selected = if self.results.is_empty() {
            None
        } else {
            Some(0)
        };
        self.table_state = TableState::default().with_selected(selected);
    }

    fn selected(&self) -> Option<&str> {
        self.table_state
            .selected()
            .and_then(|row| self.results.get(row))
            .map(String::as_str)
    }

    fn move_selection(&mut self, step: isize) {
        if self.results.is_empty() {
            return;
        }
        let current = self.table_state.selected().unwrap_or(0) as isize;
        let next = (current + step).clamp(0, self.results.len() as isize - 1);
        self.table_state.select(Some(next as usize));
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, items: &ItemCatalog) {
        use Constraint::*;
        let area = centered(area, 60, 70);
        Clear.render(area, buf);

        let block = tab_block(" Add item ");
        let inner = block.inner(area);
        block.render(area, buf);

        let [search_area, list_area, help_area] =
            Layout::vertical([Length(2), Min(0), Length(1)]).areas(inner);

        Line::from(vec![
            "Search: ".bold(),
            Span::from(self.query.as_str()),
            "_".slow_blink(),
        ])
        .render(search_area, buf);

        let rows = self.results.iter().filter_map(|index| {
            let item = items.get(index)?;
            Some(Row::new([
                Cell::from(item.base.name.as_str()),
                Cell::from(kind_label(item)).dim(),
            ]))
        });
        let table = Table::new(rows, [Fill(1), Length(8)])
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");
        StatefulWidget::render(table, list_area, buf, &mut self.table_state);

        Line::from(POPUP_HELP).dim().render(help_area, buf);
    }
}

impl BaseWeaponPopup {
    fn render(&mut self, area: Rect, buf: &mut Buffer, items: &ItemCatalog) {
        use Constraint::*;
        let area = centered(area, 50, 70);
        Clear.render(area, buf);

        let block = tab_block(&format!(" Base weapon: {} ", item_name(items, &self.item)));
        let inner = block.inner(area);
        block.render(area, buf);
        let [list_area, help_area] = Layout::vertical([Min(0), Length(1)]).areas(inner);

        let rows = self.choices.iter().filter_map(|index| {
            let item = items.get(index)?;
            let damage = item
                .weapon()
                .and_then(|w| w.damage.as_ref())
                .map(|d| format!("{} {}", d.damage_dice, d.damage_type.name.to_lowercase()))
                .unwrap_or_default();
            Some(Row::new([
                Cell::from(item.base.name.as_str()),
                Cell::from(damage).dim(),
            ]))
        });
        let table = Table::new(rows, [Fill(1), Length(18)])
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");
        StatefulWidget::render(table, list_area, buf, &mut self.table_state);
        Line::from(BASE_POPUP_HELP).dim().render(help_area, buf);
    }
}

fn render_details(
    area: Rect,
    buf: &mut Buffer,
    items: &ItemCatalog,
    selected: Option<&InventoryEntry>,
) {
    let Some(entry) = selected else {
        Paragraph::new("No item selected")
            .block(tab_block(" Details "))
            .render(area, buf);
        return;
    };
    let index = entry.item.as_str();
    let Some(item) = items.get(index) else {
        Paragraph::new(format!("'{index}' is not in the item catalog."))
            .block(tab_block(" Unknown item "))
            .render(area, buf);
        return;
    };

    let mut lines: Vec<Line<'_>> = Vec::new();
    let mut desc: &[String] = &item.base.desc;

    match &item.kind {
        ItemKind::Armor(armor) => armor_lines(&mut lines, armor),
        ItemKind::Weapon(weapon) => weapon_lines(&mut lines, weapon),
        ItemKind::Magic(magic) => {
            // The first line of a magic item's description is its summary,
            // e.g. "Ring, rare (requires attunement)".
            if let Some((summary, rest)) = item.base.desc.split_first() {
                lines.push(Line::from(summary.as_str()).italic());
                desc = rest;
            }
            magic_lines(&mut lines, magic, entry, items);
        }
        ItemKind::Other => {}
    }

    let weight = item
        .base
        .weight
        .map(format_weight)
        .unwrap_or_else(|| "–".to_string());
    let cost = item
        .base
        .cost
        .map(format_cost)
        .unwrap_or_else(|| "–".to_string());
    lines.push(Line::from(vec![
        "Weight: ".bold(),
        Span::from(weight),
        "   Cost: ".bold(),
        Span::from(cost),
    ]));

    for paragraph in desc {
        lines.push(Line::default());
        lines.push(Line::from(paragraph.as_str()));
    }

    Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(tab_block(&format!(" {} ", item.base.name)))
        .render(area, buf);
}

fn armor_lines(lines: &mut Vec<Line<'_>>, armor: &ArmorStats) {
    let category = match armor.armor_category {
        ArmorCategory::Light => "Light armor",
        ArmorCategory::Medium => "Medium armor",
        ArmorCategory::Heavy => "Heavy armor",
        ArmorCategory::Shield => "Shield",
    };
    lines.push(Line::from(category).italic());

    let ac = &armor.armor_class;
    let ac_text = if armor.armor_category == ArmorCategory::Shield {
        format!("+{}", ac.base)
    } else {
        match (ac.dex_bonus, ac.max_bonus) {
            (false, _) => ac.base.to_string(),
            (true, None) => format!("{} + Dex modifier", ac.base),
            (true, Some(max)) => format!("{} + Dex modifier (max {max})", ac.base),
        }
    };
    lines.push(stat_line("Armor Class", ac_text));
    if armor.str_minimum > 0 {
        lines.push(stat_line("Strength", armor.str_minimum.to_string()));
    }
    if armor.stealth_disadvantage {
        lines.push(stat_line("Stealth", "Disadvantage".to_string()));
    }
}

fn weapon_lines<'a>(lines: &mut Vec<Line<'a>>, weapon: &'a WeaponStats) {
    let category = match weapon.weapon_category {
        WeaponCategory::Simple => "Simple",
        WeaponCategory::Martial => "Martial",
    };
    let range = match weapon.weapon_range {
        WeaponRange::Melee => "melee",
        WeaponRange::Ranged => "ranged",
    };
    lines.push(Line::from(format!("{category} {range} weapon")).italic());

    if let Some(damage) = &weapon.damage {
        lines.push(stat_line(
            "Damage",
            format!(
                "{} {}",
                damage.damage_dice,
                damage.damage_type.name.to_lowercase()
            ),
        ));
    }
    if let Some(damage) = &weapon.two_handed_damage {
        lines.push(stat_line("Two-handed", damage.damage_dice.clone()));
    }
    if weapon.weapon_range == WeaponRange::Ranged {
        lines.push(stat_line(
            "Range",
            format_range(weapon.range.normal, weapon.range.long),
        ));
    }
    if let Some(throw) = &weapon.throw_range {
        lines.push(stat_line("Thrown", format_range(throw.normal, throw.long)));
    }
    if !weapon.properties.is_empty() {
        let names: Vec<&str> = weapon.properties.iter().map(|p| p.name.as_str()).collect();
        lines.push(stat_line("Properties", names.join(", ")));
    }
    for special in &weapon.special {
        lines.push(Line::from(special.as_str()));
    }
}

fn magic_lines(
    lines: &mut Vec<Line<'_>>,
    magic: &MagicItemStats,
    entry: &InventoryEntry,
    items: &ItemCatalog,
) {
    let rarity = match magic.rarity.name {
        RarityLevel::Common => "Common",
        RarityLevel::Uncommon => "Uncommon",
        RarityLevel::Rare => "Rare",
        RarityLevel::VeryRare => "Very rare",
        RarityLevel::Legendary => "Legendary",
        RarityLevel::Artifact => "Artifact",
        RarityLevel::Varies => "Varies",
    };
    lines.push(stat_line("Rarity", rarity.to_string()));
    if magic.requires_attunement {
        let attunement = if entry.attuned {
            "Attuned"
        } else {
            "Required, not attuned"
        };
        lines.push(stat_line("Attunement", attunement.to_string()));
    }
    if let Some(item) = items.get(&entry.item) {
        let base = match base_weapon(item) {
            None => None,
            Some(BaseWeapon::Fixed(base)) => Some(item_name(items, base)),
            Some(_) => Some(match &entry.base_item {
                Some(base) => format!("{} (b to change)", item_name(items, base)),
                None => "not chosen, press b".to_string(),
            }),
        };
        if let Some(base) = base {
            lines.push(stat_line("Base weapon", base));
        }
    }
    if !items.get(&entry.item).is_some_and(is_equippable) {
        return;
    }
    let status = match (is_active(entry, items), entry.equipped) {
        (true, _) => "Active",
        (false, false) => "Not active, equip it (e)",
        (false, true) => "Not active, attune to it (t)",
    };
    lines.push(stat_line("Status", status.to_string()));
}

pub(crate) fn stat_line(label: &str, value: String) -> Line<'static> {
    Line::from(vec![format!("{label}: ").bold(), Span::from(value)])
}

pub(crate) fn tab_block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_set(symbols::border::PLAIN)
        .padding(Padding::horizontal(1))
        .border_style(tailwind::NEUTRAL.c700)
        .title(title.to_string())
}

pub(crate) fn centered(area: Rect, width: u16, height: u16) -> Rect {
    use Constraint::*;
    let [_, middle, _] = Layout::vertical([
        Percentage((100 - height) / 2),
        Percentage(height),
        Percentage((100 - height) / 2),
    ])
    .areas(area);
    let [_, center, _] = Layout::horizontal([
        Percentage((100 - width) / 2),
        Percentage(width),
        Percentage((100 - width) / 2),
    ])
    .areas(middle);
    center
}

fn item_name(items: &ItemCatalog, index: &str) -> String {
    items
        .get(index)
        .map(|item| item.base.name.clone())
        .unwrap_or_else(|| format!("Unknown item: {index}"))
}

fn error_message(items: &ItemCatalog, error: &InventoryError) -> String {
    match error {
        InventoryError::NotEquippable(index) => {
            format!("{} can't be equipped", item_name(items, index))
        }
        InventoryError::NoAttunement(index) => {
            format!("{} doesn't require attunement", item_name(items, index))
        }
        InventoryError::TooManyAttuned => {
            format!("Already attuned to {MAX_ATTUNED} items, end one attunement (t) first")
        }
        other => other.to_string(),
    }
}

fn kind_label(item: &Item) -> &'static str {
    match item.kind {
        ItemKind::Armor(_) => "Armor",
        ItemKind::Weapon(_) => "Weapon",
        ItemKind::Magic(_) => "Magic",
        ItemKind::Other => "Gear",
    }
}

fn format_weight(pounds: f32) -> String {
    if pounds.fract() == 0.0 {
        format!("{pounds:.0} lb")
    } else {
        format!("{pounds} lb")
    }
}

fn wallet_line(wallet: &Wallet) -> Line<'static> {
    let coins = [
        ("PP", wallet.pp, tailwind::SLATE.c300),
        ("GP", wallet.gp, tailwind::AMBER.c400),
        ("EP", wallet.ep, tailwind::SKY.c300),
        ("SP", wallet.sp, tailwind::ZINC.c400),
        ("CP", wallet.cp, tailwind::ORANGE.c600),
    ];
    let mut spans = Vec::new();
    for (label, amount, color) in coins {
        spans.push(format!("{label} ").bold().fg(color));
        spans.push(format!("{amount:<6}").into());
    }
    Line::from(spans)
}

fn format_cost(cost: Cost) -> String {
    let unit = match cost.unit {
        CoinUnit::Cp => "cp",
        CoinUnit::Sp => "sp",
        CoinUnit::Ep => "ep",
        CoinUnit::Gp => "gp",
        CoinUnit::Pp => "pp",
    };
    format!("{} {unit}", cost.quantity)
}

fn format_range(normal: u32, long: Option<u32>) -> String {
    match long {
        Some(long) => format!("{normal}/{long} ft"),
        None => format!("{normal} ft"),
    }
}
