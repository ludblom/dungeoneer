use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::character::ability_scores;
use dungeoneer_api::character::spell_grants::{
    add_granted_spell, remove_granted_spell, spell_origins,
};
use dungeoneer_api::character::spellcasting::{
    expend_slot, remaining_slots, restore_slot, spell_slots, spellcasters,
};
use dungeoneer_api::character::spells::{
    add_spell, cast_spell, character_spells, remove_spell, set_prepared, spell_attack_bonus,
    spell_limits, spell_options, spell_problems, spell_save_dc, SpellError,
};
use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::spellcasting::SpellOrigin;
use dungeoneer_types::character::spellcasting::{
    CharacterSpell, Preparation, SlotKind, SpellFrom, SpellHit, SpellList, SpellSlots, SpellSource,
};
use dungeoneer_types::character::Character;
use dungeoneer_types::spell::Spell;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::confirm::{answer, render_confirm, Answer};
use crate::message::TimedMessage;
use crate::tabs::inventory::{centered, stat_line, tab_block};
use crate::tabs::overview::{abbreviation, signed};

const SPELLS_HELP: &str =
    "j/k move · a add · d remove · p prepare · c cast · Tab slots · : command · h/l tabs · q quit";
const SLOTS_HELP: &str =
    "j/k move · u use slot · r restore slot · Tab spells · : command · h/l tabs · q quit";
const POPUP_HELP: &str = "type to search · ↑/↓ move · Enter add · Tab from · Esc close";
const NEW_ORIGIN_HELP: &str = "type a name · ←/→ ability · Enter confirm · Tab from · Esc close";

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Focus {
    #[default]
    Spells,
    Slots,
}

#[derive(Default)]
pub struct SpellsTab {
    focus: Focus,
    spells_state: TableState,
    slots_state: TableState,
    popup: Option<AddSpellPopup>,
    pub(crate) message: TimedMessage,
    /// The spell waiting for "Are you sure? y/N" before it is removed.
    confirm_remove: Option<(SpellFrom, String)>,
}

struct AddSpellPopup {
    query: String,
    results: Vec<(SpellFrom, String)>,
    table_state: TableState,
    /// What the spells are added under, switched with Tab.
    choices: Vec<AddFrom>,
    choice: usize,
    new_origin: NewOrigin,
}

#[derive(Clone, PartialEq, Eq)]
enum AddFrom {
    /// Spells from the class spell lists, following the class rules.
    Classes,
    /// Any spell, under a racial trait or an origin the user named.
    Origin(SpellOrigin, Ability),
    /// Name a new origin, like a feat or an item.
    NewOrigin,
}

/// The name and ability typed in for a new origin.
struct NewOrigin {
    name: String,
    /// Index into `Ability::ALL`.
    ability: usize,
}

impl Default for NewOrigin {
    fn default() -> Self {
        NewOrigin {
            name: String::new(),
            ability: Ability::ALL
                .iter()
                .position(|a| *a == Ability::Int)
                .unwrap_or(0),
        }
    }
}

impl SpellsTab {
    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        catalog: &Catalog,
        character: &mut Character,
    ) -> bool {
        self.message.clear();

        if let Some((from, spell)) = self.confirm_remove.take() {
            match answer(key) {
                Answer::Yes => self.remove(catalog, character, &from, &spell),
                Answer::No => {}
                Answer::Waiting => self.confirm_remove = Some((from, spell)),
            }
            return true;
        }

        if let Some(mut popup) = self.popup.take() {
            if self.handle_popup_key(&mut popup, key, catalog, character) {
                self.popup = Some(popup);
            }
            return true;
        }

        if key.code == KeyCode::Tab {
            self.focus = match self.focus {
                Focus::Spells => Focus::Slots,
                Focus::Slots => Focus::Spells,
            };
            return true;
        }

        match self.focus {
            Focus::Spells => self.handle_spells_key(key, catalog, character),
            Focus::Slots => self.handle_slots_key(key, catalog, character),
        }
    }

    fn handle_spells_key(
        &mut self,
        key: KeyEvent,
        catalog: &Catalog,
        character: &mut Character,
    ) -> bool {
        let scores = scores(catalog, character);
        let known = character_spells(character, &catalog.classes, &catalog.spells, &scores);
        let selected = clamp(self.spells_state.selected(), known.len());
        let current = selected
            .and_then(|row| known.get(row))
            .map(|s| (s.from.clone(), s.spell.index.clone(), s.source, s.castable));

        match key.code {
            KeyCode::Char('j') | KeyCode::Down => move_by(&mut self.spells_state, known.len(), 1),
            KeyCode::Char('k') | KeyCode::Up => move_by(&mut self.spells_state, known.len(), -1),
            KeyCode::Char('a') => self.open_popup(catalog, character),
            KeyCode::Char('d') => {
                let Some((from, spell, source, _)) = current else {
                    return true;
                };
                if source == SpellSource::AlwaysPrepared {
                    let name = spell_name(catalog, &spell);
                    self.message
                        .show(format!("{name} is always prepared by your subclass"));
                } else {
                    self.confirm_remove = Some((from, spell));
                }
            }
            KeyCode::Char('p') => {
                let Some((from, spell, source, castable)) = current else {
                    return true;
                };
                let name = spell_name(catalog, &spell);
                let prepare = !castable;
                let result = match (source, &from) {
                    (SpellSource::Cantrip, _) => Err(format!(
                        "Cantrips are always ready, no need to prepare {name}"
                    )),
                    (SpellSource::Granted, _) | (_, SpellFrom::Grant(_)) => Err(format!(
                        "Spells from {} are always ready, no need to prepare {name}",
                        from_name(catalog, &from)
                    )),
                    (SpellSource::AlwaysPrepared, _) => {
                        Err(format!("{name} is always prepared by your subclass"))
                    }
                    (SpellSource::Prepared, _) => Err(format!(
                        "{} prepare from their class list, use a to prepare a spell or d to drop {name}",
                        from_name(catalog, &from)
                    )),
                    (_, SpellFrom::Class(class)) => set_prepared(
                        character,
                        class,
                        &spell,
                        prepare,
                        &catalog.classes,
                        &catalog.spells,
                        &scores,
                    )
                    .map_err(|e| spell_error(catalog, &e)),
                };
                self.message.show(match result {
                    Ok(()) if prepare => format!("Prepared {name}"),
                    Ok(()) => format!("{name} is no longer prepared"),
                    Err(e) => e,
                });
            }
            KeyCode::Char('c') | KeyCode::Enter => {
                let Some((from, spell, _, castable)) = current else {
                    return true;
                };
                let Some(found) = catalog.spells.get(&spell) else {
                    return true;
                };
                let name = &found.name;
                self.message.show(if !castable {
                    format!("{name} is not prepared, press p to prepare it")
                } else {
                    let slots = spell_slots(character, &catalog.classes);
                    match cast_spell(character, &from, found, &catalog.classes) {
                        Ok(None) if found.is_cantrip() => format!("Cast {name}"),
                        Ok(None) => format!("Cast {name} without a spell slot"),
                        Ok(Some(kind)) => format!(
                            "Cast {name} with a {} ({} left)",
                            slot_name(&slots, kind),
                            remaining_slots(&slots, &character.expended_slots, kind)
                        ),
                        Err(e) => format!("Can't cast {name}: {e}"),
                    }
                });
            }
            _ => return false,
        }
        true
    }

    fn remove(
        &mut self,
        catalog: &Catalog,
        character: &mut Character,
        from: &SpellFrom,
        spell: &str,
    ) {
        let name = spell_name(catalog, spell);
        self.message.show(match from {
            SpellFrom::Grant(origin) => match remove_granted_spell(character, origin, spell) {
                Ok(()) => format!("Removed {name} from {}", origin_name(catalog, origin)),
                Err(e) => spell_error(catalog, &e),
            },
            SpellFrom::Class(class) => match remove_spell(character, class, spell) {
                Ok(SpellList::Spellbook) => format!("Removed {name} from the spellbook"),
                Ok(SpellList::Prepared) => format!("{name} is no longer prepared"),
                Ok(_) => format!("Forgot {name}"),
                Err(e) => spell_error(catalog, &e),
            },
        });
    }

    fn handle_slots_key(
        &mut self,
        key: KeyEvent,
        catalog: &Catalog,
        character: &mut Character,
    ) -> bool {
        let slots = spell_slots(character, &catalog.classes);
        let kinds = slot_kinds(&slots);
        let selected = clamp(self.slots_state.selected(), kinds.len());
        let kind = selected.and_then(|row| kinds.get(row)).copied();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => move_by(&mut self.slots_state, kinds.len(), 1),
            KeyCode::Char('k') | KeyCode::Up => move_by(&mut self.slots_state, kinds.len(), -1),
            KeyCode::Char('u') | KeyCode::Enter => {
                if let Some(kind) = kind {
                    self.message.show(
                        match expend_slot(&mut character.expended_slots, &slots, kind) {
                            Ok(()) => format!("Used a {}", slot_name(&slots, kind)),
                            Err(e) => capitalize(&e.to_string()),
                        },
                    );
                }
            }
            KeyCode::Char('r') => {
                if let Some(kind) = kind {
                    self.message.show(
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

    fn open_popup(&mut self, catalog: &Catalog, character: &Character) {
        let mut choices = Vec::new();
        if !spellcasters(character, &catalog.classes, &scores(catalog, character)).is_empty() {
            choices.push(AddFrom::Classes);
        }
        for (origin, ability) in spell_origins(character, &catalog.races) {
            choices.push(AddFrom::Origin(origin, ability));
        }
        choices.push(AddFrom::NewOrigin);
        let mut popup = AddSpellPopup {
            query: String::new(),
            results: Vec::new(),
            table_state: TableState::default(),
            choices,
            choice: 0,
            new_origin: NewOrigin::default(),
        };
        popup.update_results(catalog, character);
        self.popup = Some(popup);
    }

    fn handle_popup_key(
        &mut self,
        popup: &mut AddSpellPopup,
        key: KeyEvent,
        catalog: &Catalog,
        character: &mut Character,
    ) -> bool {
        match key.code {
            KeyCode::Esc => return false,
            KeyCode::Tab | KeyCode::BackTab => {
                let count = popup.choices.len();
                popup.choice = if key.code == KeyCode::Tab {
                    (popup.choice + 1) % count
                } else {
                    (popup.choice + count - 1) % count
                };
                popup.update_results(catalog, character);
                return true;
            }
            _ => {}
        }
        if popup.current() == AddFrom::NewOrigin {
            popup.handle_new_origin_key(key, catalog, character);
            return true;
        }
        match key.code {
            KeyCode::Enter => {
                let chosen = popup
                    .table_state
                    .selected()
                    .and_then(|row| popup.results.get(row))
                    .cloned();
                if let Some((from, spell)) = chosen {
                    self.add_chosen(popup, catalog, character, &from, &spell);
                }
                return false;
            }
            KeyCode::Down => move_by(&mut popup.table_state, popup.results.len(), 1),
            KeyCode::Up => move_by(&mut popup.table_state, popup.results.len(), -1),
            KeyCode::Backspace => {
                popup.query.pop();
                popup.update_results(catalog, character);
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                popup.query.push(c);
                popup.update_results(catalog, character);
            }
            _ => {}
        }
        true
    }

    fn add_chosen(
        &mut self,
        popup: &AddSpellPopup,
        catalog: &Catalog,
        character: &mut Character,
        from: &SpellFrom,
        spell: &str,
    ) {
        let scores = scores(catalog, character);
        let name = spell_name(catalog, spell);
        self.message.show(match (from, popup.current()) {
            (SpellFrom::Grant(origin), AddFrom::Origin(_, ability)) => {
                match add_granted_spell(character, origin, ability, spell, &catalog.spells) {
                    Ok(()) => format!("Added {name} from {}", origin_name(catalog, origin)),
                    Err(e) => spell_error(catalog, &e),
                }
            }
            (SpellFrom::Class(class), _) => {
                let added = add_spell(
                    character,
                    class,
                    spell,
                    &catalog.classes,
                    &catalog.spells,
                    &scores,
                );
                match added {
                    Ok(SpellList::Cantrips) => format!("Learned the cantrip {name}"),
                    Ok(SpellList::Known) => format!("Learned {name}"),
                    Ok(SpellList::Spellbook) => {
                        format!("Copied {name} into the spellbook, press p to prepare it")
                    }
                    Ok(SpellList::Prepared) => format!("Prepared {name}"),
                    Err(e) => spell_error(catalog, &e),
                }
            }
            _ => return,
        });
        let row = character_spells(character, &catalog.classes, &catalog.spells, &scores)
            .iter()
            .position(|s| s.from == *from && s.spell.index == spell);
        if row.is_some() {
            self.spells_state.select(row);
        }
    }

    pub fn render(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        catalog: &Catalog,
        character: &Character,
    ) {
        use Constraint::*;
        let scores = scores(catalog, character);
        let slots = spell_slots(character, &catalog.classes);
        let kinds = slot_kinds(&slots);
        let header_lines = caster_lines(catalog, character, &scores);

        let [header_area, panels_area, help_area] =
            Layout::vertical([Length(header_lines.len() as u16 + 2), Min(0), Length(1)])
                .areas(area);
        let [left_area, details_area] =
            Layout::horizontal([Percentage(60), Percentage(40)]).areas(panels_area);
        let slots_height = if kinds.is_empty() {
            3
        } else {
            kinds.len() as u16 + 3
        };
        let [spells_area, slots_area] =
            Layout::vertical([Min(0), Length(slots_height)]).areas(left_area);

        Paragraph::new(header_lines)
            .block(tab_block(" Spellcasting "))
            .render(header_area, buf);

        let known = character_spells(character, &catalog.classes, &catalog.spells, &scores);
        let selected = clamp(self.spells_state.selected(), known.len());
        self.spells_state.select(selected);
        self.render_spells(spells_area, buf, catalog, &known);
        self.render_slots(slots_area, buf, character, &slots, &kinds);
        match selected.and_then(|row| known.get(row)) {
            Some(spell) => render_details(details_area, buf, catalog, spell),
            None => Paragraph::new("Press a to add spells.".dim())
                .block(tab_block(" Details "))
                .render(details_area, buf),
        }

        let help = match self.focus {
            Focus::Spells => SPELLS_HELP,
            Focus::Slots => SLOTS_HELP,
        };
        match self.message.text() {
            Some(message) => Line::from(format!(" {message}"))
                .fg(tailwind::AMBER.c400)
                .render(help_area, buf),
            None => Line::from(format!(" {help}")).dim().render(help_area, buf),
        }

        if let Some(popup) = &mut self.popup {
            popup.render(area, buf, catalog, character);
        }
        if let Some((_, spell)) = &self.confirm_remove {
            let title = format!(" Remove {} ", spell_name(catalog, spell));
            render_confirm(&title, "Are you sure? y/N", area, buf);
        }
    }

    fn render_spells(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        catalog: &Catalog,
        known: &[CharacterSpell<'_>],
    ) {
        use Constraint::*;
        let several = known.iter().any(|k| k.from != known[0].from);
        let rows = known.iter().map(|known| {
            let spell = known.spell;
            let status = match known.source {
                SpellSource::AlwaysPrepared => "always",
                SpellSource::Prepared => "prepared",
                SpellSource::Spellbook if known.castable => "prepared",
                SpellSource::Spellbook => "in book",
                SpellSource::Cantrip | SpellSource::Known | SpellSource::Granted => "",
            };
            let mut cells = vec![
                Cell::from(level_label(spell.level)),
                Cell::from(spell.name.clone()),
            ];
            if several {
                cells.push(Cell::from(from_name(catalog, &known.from)));
            }
            cells.extend([
                Cell::from(hit_label(known.hit)),
                Cell::from(status),
                Cell::from(short_casting_time(&spell.casting_time)),
                Cell::from(spell.range.clone()),
                Cell::from(flags(spell)),
            ]);
            let row = Row::new(cells);
            if known.castable {
                row
            } else {
                row.dim()
            }
        });
        let mut titles = vec!["LVL", "NAME"];
        let mut widths = vec![Length(3), Fill(1)];
        if several {
            titles.push("FROM");
            widths.push(Length(12));
        }
        titles.extend(["HIT/DC", "STATUS", "TIME", "RANGE", ""]);
        widths.extend([Length(6), Length(8), Length(8), Length(12), Length(3)]);
        let table = Table::new(rows, widths)
            .header(
                Row::new(titles.into_iter().map(Cell::from))
                    .bold()
                    .fg(tailwind::SLATE.c400),
            )
            .block(focus_block(" Spells ", self.focus == Focus::Spells))
            .row_highlight_style(highlight(self.focus == Focus::Spells))
            .highlight_symbol(marker(self.focus == Focus::Spells));
        StatefulWidget::render(table, area, buf, &mut self.spells_state);
    }

    fn render_slots(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        character: &Character,
        slots: &SpellSlots,
        kinds: &[SlotKind],
    ) {
        use Constraint::*;
        let focused = self.focus == Focus::Slots;
        if kinds.is_empty() {
            Paragraph::new("No spell slots.".dim())
                .block(focus_block(" Spell slots ", focused))
                .render(area, buf);
            return;
        }
        let selected = clamp(self.slots_state.selected(), kinds.len());
        self.slots_state.select(selected);
        let rows = kinds.iter().map(|&kind| {
            let max = slot_maximum(slots, kind);
            let left = remaining_slots(slots, &character.expended_slots, kind);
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
            .block(focus_block(" Spell slots ", focused))
            .row_highlight_style(highlight(focused))
            .highlight_symbol(marker(focused));
        StatefulWidget::render(table, area, buf, &mut self.slots_state);
    }
}

impl AddSpellPopup {
    fn current(&self) -> AddFrom {
        self.choices[self.choice].clone()
    }

    fn handle_new_origin_key(&mut self, key: KeyEvent, catalog: &Catalog, character: &Character) {
        let abilities = Ability::ALL.len();
        let new = &mut self.new_origin;
        match key.code {
            KeyCode::Left => new.ability = (new.ability + abilities - 1) % abilities,
            KeyCode::Right => new.ability = (new.ability + 1) % abilities,
            KeyCode::Backspace => {
                new.name.pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                new.name.push(c);
            }
            KeyCode::Enter => {
                let name = new.name.trim().to_string();
                if name.is_empty() {
                    return;
                }
                let origin = SpellOrigin::Other(name);
                let existing = self
                    .choices
                    .iter()
                    .position(|c| matches!(c, AddFrom::Origin(o, _) if *o == origin));
                self.choice = match existing {
                    Some(index) => index,
                    None => {
                        let ability = Ability::ALL[new.ability];
                        self.choices
                            .insert(self.choice, AddFrom::Origin(origin, ability));
                        self.choice
                    }
                };
                self.new_origin = NewOrigin::default();
                self.query.clear();
                self.update_results(catalog, character);
            }
            _ => {}
        }
    }

    fn update_results(&mut self, catalog: &Catalog, character: &Character) {
        let query = self.query.to_lowercase();
        let chosen = character_spells(
            character,
            &catalog.classes,
            &catalog.spells,
            &scores(catalog, character),
        );
        let not_chosen = |from: &SpellFrom, spell: &Spell| {
            !chosen
                .iter()
                .any(|c| c.from == *from && c.spell.index == spell.index)
        };
        self.results = match self.current() {
            AddFrom::Classes => character
                .classes
                .iter()
                .flat_map(|selection| {
                    let from = SpellFrom::Class(selection.class.clone());
                    spell_options(selection, &catalog.classes, &catalog.spells)
                        .into_iter()
                        .filter(|spell| spell.name.to_lowercase().contains(&query))
                        .filter(|spell| not_chosen(&from, spell))
                        .map(|spell| (from.clone(), spell.index.clone()))
                        .collect::<Vec<_>>()
                })
                .collect(),
            AddFrom::Origin(origin, _) => {
                let from = SpellFrom::Grant(origin);
                let mut spells: Vec<&Spell> = catalog
                    .spells
                    .all()
                    .filter(|spell| spell.name.to_lowercase().contains(&query))
                    .filter(|spell| not_chosen(&from, spell))
                    .collect();
                spells.sort_by(|a, b| (a.level, &a.name).cmp(&(b.level, &b.name)));
                spells
                    .into_iter()
                    .map(|spell| (from.clone(), spell.index.clone()))
                    .collect()
            }
            AddFrom::NewOrigin => Vec::new(),
        };
        let first = (!self.results.is_empty()).then_some(0);
        self.table_state = TableState::default().with_selected(first);
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
        use Constraint::*;
        let area = centered(area, 70, 80);
        Clear.render(area, buf);
        let block = tab_block(" Add spell ");
        let inner = block.inner(area);
        block.render(area, buf);
        let [from_area, search_area, list_area, help_area] =
            Layout::vertical([Length(1), Length(2), Min(0), Length(1)]).areas(inner);

        let label = match self.current() {
            AddFrom::Classes => "Class spell lists".to_string(),
            AddFrom::Origin(origin, ability) => {
                format!(
                    "{} ({})",
                    origin_name(catalog, &origin),
                    abbreviation(ability)
                )
            }
            AddFrom::NewOrigin => "Other…".to_string(),
        };
        Line::from(vec![
            "From: ".bold(),
            label.fg(tailwind::AMBER.c400),
            format!(
                "   ({}/{}, Tab to change)",
                self.choice + 1,
                self.choices.len()
            )
            .dim(),
        ])
        .render(from_area, buf);

        if self.current() == AddFrom::NewOrigin {
            let new = &self.new_origin;
            Paragraph::new(vec![
                Line::from(vec![
                    "Name: ".bold(),
                    Span::from(new.name.as_str()),
                    "_".slow_blink(),
                ]),
                Line::from(vec![
                    "Ability: ".bold(),
                    format!("◀ {} ▶", abbreviation(Ability::ALL[new.ability])).into(),
                ]),
                Line::default(),
                Line::from(
                    "Name what gives the spells, like a feat, an item or a gift from the DM.",
                )
                .dim(),
                Line::from("Its spells use the ability you pick here for attacks and save DCs.")
                    .dim(),
            ])
            .wrap(Wrap { trim: false })
            .render(search_area.union(list_area), buf);
            Line::from(NEW_ORIGIN_HELP).dim().render(help_area, buf);
            return;
        }

        Line::from(vec![
            "Search: ".bold(),
            Span::from(self.query.as_str()),
            "_".slow_blink(),
        ])
        .render(search_area, buf);

        let several = self.current() == AddFrom::Classes && character.classes.len() > 1;
        let rows = self.results.iter().filter_map(|(from, index)| {
            let spell = catalog.spells.get(index)?;
            let mut cells = vec![
                Cell::from(level_label(spell.level)),
                Cell::from(spell.name.as_str()),
                Cell::from(spell.school.name.as_str()).dim(),
            ];
            if several {
                cells.push(Cell::from(from_name(catalog, from)).dim());
            }
            Some(Row::new(cells))
        });
        let mut widths = vec![Length(3), Fill(1), Length(14)];
        if several {
            widths.push(Length(10));
        }
        let table = Table::new(rows, widths)
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");
        StatefulWidget::render(table, list_area, buf, &mut self.table_state);
        Line::from(POPUP_HELP).dim().render(help_area, buf);
    }
}

fn caster_lines(
    catalog: &Catalog,
    character: &Character,
    scores: &AbilityScores,
) -> Vec<Line<'static>> {
    let casters = spellcasters(character, &catalog.classes, scores);
    let origins = spell_origins(character, &catalog.races);
    if casters.is_empty() && origins.is_empty() {
        return vec![Line::from("No spellcasting yet.").dim()];
    }
    // Pad the names so the numbers after them line up.
    let width = casters
        .iter()
        .map(|caster| caster.name.chars().count())
        .chain(
            origins
                .iter()
                .map(|(origin, _)| origin_name(catalog, origin).chars().count()),
        )
        .max()
        .unwrap_or(0)
        + 2;
    let mut lines = Vec::new();
    for caster in casters {
        let Some(selection) = character.classes.iter().find(|s| s.class == caster.class) else {
            continue;
        };
        let Some(limits) = spell_limits(selection, &catalog.classes, scores) else {
            continue;
        };
        let choices = &selection.spells;
        let count = |got: usize, allowed: u32| {
            let text = format!("{got}/{allowed}");
            if got as u32 > allowed {
                text.red()
            } else {
                text.into()
            }
        };
        let mut spans: Vec<Span<'static>> = vec![
            format!("{:<width$}", caster.name).bold(),
            format!(
                "{}  Spell attack {}  Save DC {}   Cantrips ",
                abbreviation(caster.ability),
                signed(caster.attack_bonus),
                caster.save_dc
            )
            .into(),
            count(choices.cantrips.len(), limits.cantrips),
        ];
        match limits.preparation {
            Preparation::Known => {
                spans.push("   Known ".into());
                spans.push(count(choices.known.len(), limits.known.unwrap_or(0)));
            }
            Preparation::Prepared => {
                spans.push("   Prepared ".into());
                spans.push(count(choices.prepared.len(), limits.prepared.unwrap_or(0)));
            }
            Preparation::Spellbook => {
                spans.push(format!("   Spellbook {}   Prepared ", choices.spellbook.len()).into());
                spans.push(count(choices.prepared.len(), limits.prepared.unwrap_or(0)));
            }
        }
        spans.push(format!("   Up to level {}", limits.max_level).dim());
        lines.push(Line::from(spans));
        let problems = spell_problems(selection, &catalog.classes, &catalog.spells, scores);
        if let Some(first) = problems.first() {
            lines.push(
                Line::from(format!(
                    "  {} problem(s) in the save file: {}",
                    problems.len(),
                    spell_error(catalog, first)
                ))
                .fg(tailwind::RED.c400),
            );
        }
    }
    for (origin, ability) in origins {
        let count = character
            .spell_grants
            .iter()
            .find(|grant| grant.origin == origin)
            .map_or(0, |grant| grant.spells.len());
        lines.push(Line::from(vec![
            format!("{:<width$}", origin_name(catalog, &origin)).bold(),
            format!(
                "{}  Spell attack {}  Save DC {}   Spells {count}",
                abbreviation(ability),
                signed(spell_attack_bonus(character, scores, ability)),
                spell_save_dc(character, scores, ability)
            )
            .into(),
        ]));
    }
    lines
}

fn render_details(area: Rect, buf: &mut Buffer, catalog: &Catalog, known: &CharacterSpell<'_>) {
    let spell = known.spell;
    let school = &spell.school.name;
    let kind = if spell.is_cantrip() {
        format!("{school} cantrip")
    } else {
        format!("{} level {}", ordinal(spell.level), school.to_lowercase())
    };
    let mut lines = vec![Line::from(kind).italic()];
    let mut components = spell.components.join(", ");
    if let Some(material) = &spell.material {
        components.push_str(&format!(" ({material})"));
    }
    let mut duration = spell.duration.clone();
    if spell.concentration {
        duration = format!("Concentration, {}", duration.to_lowercase());
    }
    lines.push(stat_line("Casting time", spell.casting_time.clone()));
    lines.push(stat_line("Range", spell.range.clone()));
    lines.push(stat_line("Components", components));
    lines.push(stat_line("Duration", duration));
    if spell.ritual {
        lines.push(stat_line("Ritual", "Yes".to_string()));
    }
    let status = match known.source {
        SpellSource::Cantrip => "Cantrip".to_string(),
        SpellSource::Known => "Known".to_string(),
        SpellSource::Prepared => "Prepared".to_string(),
        SpellSource::AlwaysPrepared => "Always prepared (subclass)".to_string(),
        SpellSource::Spellbook if known.castable => "In spellbook, prepared".to_string(),
        SpellSource::Spellbook => "In spellbook, not prepared".to_string(),
        SpellSource::Granted => "Always ready".to_string(),
    };
    lines.push(stat_line(
        "Status",
        format!("{status} · {}", from_name(catalog, &known.from)),
    ));
    let cast_with = abbreviation(known.ability);
    match known.hit {
        Some(SpellHit::Attack(bonus)) => lines.push(stat_line(
            "Spell attack",
            format!("{} (cast with {cast_with})", signed(bonus)),
        )),
        Some(SpellHit::Save { ability, dc }) => lines.push(stat_line(
            "Saving throw",
            format!("{} {dc} (cast with {cast_with})", abbreviation(ability)),
        )),
        None => {}
    }
    for paragraph in &spell.desc {
        lines.push(Line::default());
        lines.push(Line::from(paragraph.clone()));
    }
    for paragraph in &spell.higher_level {
        lines.push(Line::default());
        lines.push(Line::from(vec![
            "At higher levels. ".bold().italic(),
            Span::from(paragraph.clone()),
        ]));
    }
    Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(tab_block(&format!(" {} ", spell.name)))
        .render(area, buf);
}

fn scores(catalog: &Catalog, character: &Character) -> AbilityScores {
    ability_scores(character, &catalog.races, &catalog.classes).unwrap_or(character.base_scores)
}

fn clamp(selected: Option<usize>, len: usize) -> Option<usize> {
    (len > 0).then(|| selected.unwrap_or(0).min(len - 1))
}

fn move_by(state: &mut TableState, len: usize, step: isize) {
    if len == 0 {
        state.select(None);
        return;
    }
    let current = state.selected().unwrap_or(0).min(len - 1) as isize;
    state.select(Some((current + step).clamp(0, len as isize - 1) as usize));
}

fn focus_block(title: &str, focused: bool) -> Block<'static> {
    let block = tab_block(title);
    if focused {
        block.border_style(tailwind::SLATE.c300)
    } else {
        block
    }
}

fn highlight(focused: bool) -> Style {
    if focused {
        Style::new().reversed()
    } else {
        Style::new()
    }
}

fn marker(focused: bool) -> &'static str {
    if focused {
        "> "
    } else {
        "  "
    }
}

fn level_label(level: u32) -> String {
    if level == 0 {
        "C".to_string()
    } else {
        level.to_string()
    }
}

fn short_casting_time(casting_time: &str) -> String {
    match casting_time {
        "1 action" => "action".to_string(),
        "1 bonus action" => "bonus".to_string(),
        "1 reaction" => "reaction".to_string(),
        other => other.to_string(),
    }
}

fn flags(spell: &Spell) -> String {
    let mut flags = String::new();
    if spell.concentration {
        flags.push('C');
    }
    if spell.ritual {
        flags.push('R');
    }
    flags
}

fn class_name(catalog: &Catalog, class: &str) -> String {
    catalog
        .classes
        .class(class)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| class.to_string())
}

fn origin_name(catalog: &Catalog, origin: &SpellOrigin) -> String {
    match origin {
        SpellOrigin::Race(index) => catalog
            .races
            .race_trait(index)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| index.clone()),
        SpellOrigin::Other(name) => name.clone(),
    }
}

fn from_name(catalog: &Catalog, from: &SpellFrom) -> String {
    match from {
        SpellFrom::Class(class) => class_name(catalog, class),
        SpellFrom::Grant(origin) => origin_name(catalog, origin),
    }
}

/// `+8` for an attack roll, `DEX 15` for a saving throw, empty otherwise.
fn hit_label(hit: Option<SpellHit>) -> String {
    match hit {
        Some(SpellHit::Attack(bonus)) => signed(bonus),
        Some(SpellHit::Save { ability, dc }) => format!("{} {dc}", abbreviation(ability)),
        None => String::new(),
    }
}

fn spell_name(catalog: &Catalog, index: &str) -> String {
    catalog
        .spells
        .get(index)
        .map(|s| s.name.clone())
        .unwrap_or_else(|| index.to_string())
}

fn spell_error(catalog: &Catalog, error: &SpellError) -> String {
    let name = |index: &str| spell_name(catalog, index);
    match error {
        SpellError::NotOnClassList { spell, class } => format!(
            "{} is not on the {} spell list",
            name(spell),
            class_name(catalog, class)
        ),
        SpellError::LevelTooHigh { spell, max } => format!(
            "{} is too high level, you can cast up to level {max}",
            name(spell)
        ),
        SpellError::AlreadyChosen(spell) => format!("{} is already chosen", name(spell)),
        SpellError::NotChosen(spell) => format!("{} is not chosen", name(spell)),
        SpellError::NotInSpellbook(spell) => format!("{} is not in the spellbook", name(spell)),
        SpellError::AlwaysPrepared(spell) => {
            format!("{} is always prepared by your subclass", name(spell))
        }
        SpellError::NothingToPrepare(class) => format!(
            "{} know their spells and don't prepare them",
            class_name(catalog, class)
        ),
        SpellError::TooMany { .. } => capitalize(&error.to_string()),
        SpellError::NotASpellcaster(class) => {
            format!("{} can't cast spells yet", class_name(catalog, class))
        }
        SpellError::UnknownSpell(spell) => format!("Unknown spell '{spell}'"),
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
