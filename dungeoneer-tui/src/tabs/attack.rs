use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::character::ability_scores;
use dungeoneer_api::character::attack::{attacks, Attack, AttackDamage};
use dungeoneer_api::equipment::weapons::WeaponError;
use dungeoneer_types::character::Character;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::tabs::inventory::tab_block;
use crate::tabs::overview::{abbreviation, signed};

const HELP: &str = "j/k move · : command · h/l tabs · q quit";

#[derive(Default)]
pub struct AttackTab {
    table_state: TableState,
}

impl AttackTab {
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        let step = match key.code {
            KeyCode::Char('j') | KeyCode::Down => 1,
            KeyCode::Char('k') | KeyCode::Up => -1,
            _ => return false,
        };
        let current = self.table_state.selected().unwrap_or(0) as isize;
        self.table_state
            .select(Some((current + step).max(0) as usize));
        true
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
        let rows = attacks(
            character,
            &catalog.items,
            &catalog.races,
            &catalog.classes,
            &scores,
        );
        let selected = self
            .table_state
            .selected()
            .unwrap_or(0)
            .min(rows.len().saturating_sub(1));
        self.table_state.select(Some(selected));

        let [panels_area, help_area] = Layout::vertical([Min(0), Length(1)]).areas(area);
        let [table_area, details_area] =
            Layout::horizontal([Percentage(60), Percentage(40)]).areas(panels_area);

        self.render_table(table_area, buf, catalog, &rows);
        match rows.get(selected) {
            Some(Ok(attack)) => render_details(details_area, buf, catalog, attack),
            Some(Err(error)) => render_problem(details_area, buf, catalog, error),
            None => {}
        }
        Line::from(format!(" {HELP}")).dim().render(help_area, buf);
    }

    fn render_table(
        &mut self,
        area: Rect,
        buf: &mut Buffer,
        catalog: &Catalog,
        rows: &[Result<Attack, WeaponError>],
    ) {
        use Constraint::*;
        let header = Row::new(["ATTACK", "RANGE", "HIT", "DAMAGE", "TYPE"].map(Cell::from))
            .bold()
            .fg(tailwind::SLATE.c400);
        let rows = rows.iter().map(|row| match row {
            Ok(attack) => {
                let damage_type = attack
                    .damage
                    .as_ref()
                    .map(|d| d.damage_type.clone())
                    .unwrap_or_default();
                let hit = Line::from(signed(attack.to_hit)).alignment(Alignment::Right);
                Row::new([
                    Cell::from(attack.name.clone()),
                    Cell::from(range_text(attack)),
                    Cell::from(if attack.proficient { hit } else { hit.dim() }),
                    Cell::from(damage_text(attack)),
                    Cell::from(damage_type),
                ])
            }
            Err(error) => Row::new([
                Cell::from(error_item_name(catalog, error)),
                Cell::from("–"),
                Cell::default(),
                Cell::from(Line::from(error_hint(error)).fg(tailwind::AMBER.c400)),
            ]),
        });
        let table = Table::new(rows, [Fill(2), Length(14), Length(4), Fill(1), Length(12)])
            .column_spacing(2)
            .header(header)
            .block(tab_block(" Attacks "))
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");
        StatefulWidget::render(table, area, buf, &mut self.table_state);
    }
}

fn render_details(area: Rect, buf: &mut Buffer, catalog: &Catalog, attack: &Attack) {
    let mut lines: Vec<Line<'_>> = Vec::new();
    if let Some(base) = &attack.base_weapon {
        lines.push(stat_line("Base weapon", base.clone()));
    }
    let mut parts = vec![abbreviation(attack.ability).to_string()];
    if attack.proficient {
        parts.push("proficiency".to_string());
    }
    if attack.magic_bonus != 0 {
        parts.push(format!("magic {}", signed(attack.magic_bonus)));
    }
    let mut to_hit = format!("{} ({})", signed(attack.to_hit), parts.join(" + "));
    if !attack.proficient {
        to_hit.push_str(", not proficient");
    }
    lines.push(stat_line("To hit", to_hit));
    if let Some(damage) = &attack.damage {
        lines.push(stat_line(
            "Damage",
            format!(
                "{} {}",
                dice_text(damage),
                damage.damage_type.to_lowercase()
            ),
        ));
    }
    if let Some(damage) = &attack.two_handed_damage {
        lines.push(stat_line("Two-handed", dice_text(damage)));
    }
    lines.push(stat_line("Range", range_text(attack)));
    if !attack.properties.is_empty() {
        lines.push(stat_line("Properties", attack.properties.join(", ")));
    }
    if attack.item.is_none() {
        lines.push(Line::default());
        lines.push(Line::from(
            "A punch, kick, head-butt or similar blow. Everyone is proficient.",
        ));
    }

    let item = attack.item.as_deref().and_then(|i| catalog.items.get(i));
    if let Some(item) = item.filter(|i| i.magic().is_some()) {
        for paragraph in &item.base.desc {
            lines.push(Line::default());
            lines.push(Line::from(paragraph.as_str()));
        }
    }

    Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(tab_block(&format!(" {} ", attack.name)))
        .render(area, buf);
}

fn render_problem(area: Rect, buf: &mut Buffer, catalog: &Catalog, error: &WeaponError) {
    let text = match error {
        WeaponError::NeedsBaseWeapon(_) => {
            "This magic weapon can be one of several weapons. Choose which one in the \
             Inventory tab: select it and press b."
                .to_string()
        }
        WeaponError::InvalidBaseWeapon { base, .. } => format!(
            "'{base}' can't be the base weapon of this item. Choose another in the \
             Inventory tab: select it and press b."
        ),
        WeaponError::UnknownItem(index) => format!("'{index}' is not in the item catalog."),
        WeaponError::NotAWeapon(index) => format!("'{index}' is not a weapon."),
    };
    Paragraph::new(text)
        .wrap(Wrap { trim: false })
        .block(tab_block(&format!(" {} ", error_item_name(catalog, error))))
        .render(area, buf);
}

fn error_item_name(catalog: &Catalog, error: &WeaponError) -> String {
    let index = match error {
        WeaponError::UnknownItem(index)
        | WeaponError::NotAWeapon(index)
        | WeaponError::NeedsBaseWeapon(index)
        | WeaponError::InvalidBaseWeapon { item: index, .. } => index,
    };
    catalog
        .items
        .get(index)
        .map(|i| i.base.name.clone())
        .unwrap_or_else(|| index.clone())
}

fn error_hint(error: &WeaponError) -> &'static str {
    match error {
        WeaponError::NeedsBaseWeapon(_) | WeaponError::InvalidBaseWeapon { .. } => "no base weapon",
        WeaponError::UnknownItem(_) | WeaponError::NotAWeapon(_) => "unknown item",
    }
}

fn range_text(attack: &Attack) -> String {
    let ranged = attack.range.map(|r| match r.long {
        Some(long) => format!("{}/{long} ft", r.normal),
        None => format!("{} ft", r.normal),
    });
    match (attack.reach, ranged) {
        (Some(reach), Some(thrown)) => format!("{reach} ft, {thrown}"),
        (Some(reach), None) => format!("{reach} ft"),
        (None, Some(ranged)) => ranged,
        (None, None) => "–".to_string(),
    }
}

fn damage_text(attack: &Attack) -> String {
    let Some(damage) = &attack.damage else {
        return "–".to_string();
    };
    match &attack.two_handed_damage {
        Some(two_handed) => format!("{} / {}", dice_text(damage), dice_text(two_handed)),
        None => dice_text(damage),
    }
}

fn dice_text(damage: &AttackDamage) -> String {
    match (&damage.dice, damage.bonus) {
        (None, bonus) => bonus.max(0).to_string(),
        (Some(dice), 0) => dice.clone(),
        (Some(dice), bonus) => format!("{dice}{bonus:+}"),
    }
}

fn stat_line(label: &str, value: String) -> Line<'static> {
    Line::from(vec![format!("{label}: ").bold(), Span::from(value)])
}
