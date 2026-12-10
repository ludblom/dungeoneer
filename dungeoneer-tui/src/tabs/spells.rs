use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::character::ability_scores;
use dungeoneer_api::character::spellcasting::{
    expend_slot, remaining_slots, restore_slot, spell_slots, spellcasters, SlotKind, SpellSlots,
};
use dungeoneer_types::character::Character;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::tabs::inventory::tab_block;
use crate::tabs::overview::{abbreviation, signed};

const HELP: &str = "j/k move · u use slot · r restore slot · : command · h/l tabs · q quit";
const REST_HINT: &str = ":LongRest restores HP and all slots · :ShortRest restores pact slots";

#[derive(Default)]
pub struct SpellsTab {
    table_state: TableState,
    message: Option<String>,
}

impl SpellsTab {
    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        catalog: &Catalog,
        character: &mut Character,
    ) -> bool {
        self.message = None;
        let slots = spell_slots(character, &catalog.classes);
        let kinds = slot_kinds(&slots);
        let selected = self.selected(kinds.len());
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.table_state
                    .select(Some((selected + 1).min(kinds.len().saturating_sub(1))));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.table_state.select(Some(selected.saturating_sub(1)));
            }
            KeyCode::Char('u') | KeyCode::Enter => {
                if let Some(&kind) = kinds.get(selected) {
                    self.message = Some(
                        match expend_slot(&mut character.expended_slots, &slots, kind) {
                            Ok(()) => format!("Used a {}", slot_name(&slots, kind)),
                            Err(e) => capitalize(&e.to_string()),
                        },
                    );
                }
            }
            KeyCode::Char('r') => {
                if let Some(&kind) = kinds.get(selected) {
                    self.message = Some(
                        match restore_slot(&mut character.expended_slots, &slots, kind) {
                            Ok(()) => format!("Restored a {}", slot_name(&slots, kind)),
                            Err(e) => capitalize(&e.to_string()),
                        },
                    );
                }
            }
            _ => return false,
        }
        true
    }

    fn selected(&self, rows: usize) -> usize {
        self.table_state
            .selected()
            .unwrap_or(0)
            .min(rows.saturating_sub(1))
    }

    pub fn render(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        catalog: &Catalog,
        character: &Character,
    ) {
        use Constraint::*;
        let scores = ability_scores(character, &catalog.races, &catalog.classes)
            .unwrap_or(character.base_scores);
        let casters = spellcasters(character, &catalog.classes, &scores);
        let slots = spell_slots(character, &catalog.classes);
        let kinds = slot_kinds(&slots);

        let casters_height = casters.len().max(1) as u16 + 3;
        let [casters_area, slots_area, hint_area, help_area] =
            Layout::vertical([Length(casters_height), Min(0), Length(1), Length(1)]).areas(area);

        let header = Row::new(["CLASS", "ABILITY", "SPELL ATTACK", "SAVE DC"].map(Cell::from))
            .bold()
            .fg(tailwind::SLATE.c400);
        let caster_rows = casters.iter().map(|caster| {
            Row::new([
                Cell::from(caster.name.clone()),
                Cell::from(abbreviation(caster.ability)),
                Cell::from(signed(caster.attack_bonus)),
                Cell::from(caster.save_dc.to_string()),
            ])
        });
        if casters.is_empty() {
            Paragraph::new("No spellcasting yet.".dim())
                .block(tab_block(" Spellcasting "))
                .render(casters_area, buf);
        } else {
            let table = Table::new(caster_rows, [Length(14), Length(9), Length(14), Length(8)])
                .header(header)
                .block(tab_block(" Spellcasting "));
            Widget::render(table, casters_area, buf);
        }

        let selected = self.selected(kinds.len());
        self.table_state
            .select((!kinds.is_empty()).then_some(selected));
        if kinds.is_empty() {
            Paragraph::new("No spell slots.".dim())
                .block(tab_block(" Spell slots "))
                .render(slots_area, buf);
        } else {
            let rows = kinds.iter().map(|&kind| {
                let max = slot_maximum(&slots, kind);
                let left = remaining_slots(&slots, &character.expended_slots, kind);
                let dots = format!(
                    "{}{}",
                    "●".repeat(left as usize),
                    "○".repeat(max.saturating_sub(left) as usize)
                );
                let label = match kind {
                    SlotKind::Spell(level) => ordinal(level),
                    SlotKind::Pact => {
                        format!("Pact ({})", ordinal(slots.pact.map_or(0, |p| p.level)))
                    }
                };
                let dots = if left == 0 {
                    Line::from(dots).dim()
                } else {
                    Line::from(dots).fg(tailwind::SKY.c400)
                };
                Row::new([
                    Cell::from(label),
                    Cell::from(dots),
                    Cell::from(format!("{left}/{max}")),
                ])
            });
            let table = Table::new(rows, [Length(12), Length(10), Length(6)])
                .header(
                    Row::new(["LEVEL", "SLOTS", "LEFT"].map(Cell::from))
                        .bold()
                        .fg(tailwind::SLATE.c400),
                )
                .block(tab_block(" Spell slots "))
                .row_highlight_style(Style::new().reversed())
                .highlight_symbol("> ");
            StatefulWidget::render(table, slots_area, buf, &mut self.table_state);
        }

        Line::from(format!(" {REST_HINT}"))
            .dim()
            .render(hint_area, buf);
        match &self.message {
            Some(message) => Line::from(format!(" {message}"))
                .fg(tailwind::AMBER.c400)
                .render(help_area, buf),
            None => Line::from(format!(" {HELP}")).dim().render(help_area, buf),
        }
    }
}

fn slot_kinds(slots: &SpellSlots) -> Vec<SlotKind> {
    let mut kinds: Vec<SlotKind> = (1..=9)
        .filter(|&level| slots.spell_slots[level as usize - 1] > 0)
        .map(SlotKind::Spell)
        .collect();
    if slots.pact.is_some() {
        kinds.push(SlotKind::Pact);
    }
    kinds
}

fn slot_maximum(slots: &SpellSlots, kind: SlotKind) -> u32 {
    match kind {
        SlotKind::Spell(level) => slots.spell_slots[level as usize - 1],
        SlotKind::Pact => slots.pact.map_or(0, |p| p.count),
    }
}

fn slot_name(slots: &SpellSlots, kind: SlotKind) -> String {
    match kind {
        SlotKind::Spell(level) => format!("{} level slot", ordinal(level)),
        SlotKind::Pact => format!(
            "pact slot ({} level)",
            ordinal(slots.pact.map_or(0, |p| p.level))
        ),
    }
}

fn ordinal(level: u32) -> String {
    let suffix = match level {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    };
    format!("{level}{suffix}")
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
