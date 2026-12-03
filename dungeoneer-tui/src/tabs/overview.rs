use dungeoneer_api::abilities::ability_modifier;
use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::character::{
    ability_scores, armor_class, initiative, proficiency_bonus, saving_throw, walking_speed,
};
use dungeoneer_api::race::{darkvision, race_name, racial_defenses};
use dungeoneer_api::skills::{passive_score, skill_ability, skill_modifier};
use dungeoneer_types::ability::{Ability, AbilityScores};
use dungeoneer_types::character::Character;
use dungeoneer_types::defense::Defense;
use dungeoneer_types::skill::Skill;
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

/// Shown where a value needs data the character doesn't have yet
/// (e.g. proficiency bonus and HP need a class and level).
const MISSING: &str = "—";
/// Markers for proficient / not proficient saves and skills.
const PROFICIENT: &str = "●";
const NOT_PROFICIENT: &str = "○";

/// The Overview tab. It only reads the character; all numbers come from
/// `dungeoneer-api`.
pub fn render(area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
    use Constraint::*;

    // If the race is unknown (e.g. homebrew), show the base scores.
    let scores = ability_scores(character, &catalog.races);
    let race_known = scores.is_ok();
    let scores = scores.unwrap_or(character.base_scores);

    let [top, bottom] = Layout::vertical([Length(5), Min(0)]).areas(area);
    let [abilities_area, combat_area] = Layout::horizontal([Min(0), Length(38)]).areas(top);
    let [saves_area, skills_area, right_area] =
        Layout::horizontal([Length(26), Length(36), Min(0)]).areas(bottom);
    let [senses_area, defenses_area] = Layout::vertical([Length(6), Min(0)]).areas(right_area);

    let mut title = format!(
        " {} · {} · Level {} ",
        character.name,
        race_name(&character.race, &catalog.races),
        character.level
    );
    if !race_known {
        title.push_str("(unknown race, no racial bonuses) ");
    }

    render_abilities(abilities_area, buf, &title, &scores);
    render_combat(combat_area, buf, catalog, character, &scores);
    render_saves(saves_area, buf, character, &scores);
    render_skills(skills_area, buf, character, &scores);
    render_senses(senses_area, buf, catalog, character, &scores);
    render_defenses(defenses_area, buf, catalog, character);
}

fn render_abilities(area: Rect, buf: &mut Buffer, title: &str, scores: &AbilityScores) {
    let block = block(title);
    let inner = block.inner(area);
    block.render(area, buf);

    let columns = Layout::horizontal([Constraint::Ratio(1, 6); 6]).split(inner);
    for (ability, column) in Ability::ALL.into_iter().zip(columns.iter()) {
        let lines = vec![
            Line::from(abbreviation(ability)).fg(tailwind::SLATE.c400),
            Line::from(signed(ability_modifier(scores, ability))).bold(),
            Line::from(scores.get(ability).to_string()).dim(),
        ];
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .render(*column, buf);
    }
}

fn render_combat(
    area: Rect,
    buf: &mut Buffer,
    catalog: &Catalog,
    character: &Character,
    scores: &AbilityScores,
) {
    let ac = armor_class(character, &catalog.items, scores);
    let speed = walking_speed(character, &catalog.races, &catalog.items, scores)
        .map(|s| format!("{s} ft"))
        .unwrap_or_else(|| MISSING.to_string());

    let rows = [
        stat_row(
            "AC",
            ac.to_string(),
            "Prof. bonus",
            signed(proficiency_bonus(character.level)),
        ),
        stat_row(
            "HP",
            format!("{MISSING} / {MISSING}"),
            "Initiative",
            signed(initiative(scores)),
        ),
        stat_row("Speed", speed, "", String::new()),
    ];
    let widths = [
        Constraint::Length(5),
        Constraint::Length(6),
        Constraint::Length(11),
        Constraint::Length(3),
    ];
    let table = Table::new(rows, widths)
        .column_spacing(2)
        .block(block(" Combat "));
    Widget::render(table, area, buf);
}

fn render_saves(area: Rect, buf: &mut Buffer, character: &Character, scores: &AbilityScores) {
    let saves = &character.proficiencies.saving_throws;
    // Two columns: STR/DEX/CON on the left, INT/WIS/CHA on the right.
    let rows = (0..3).map(|i| {
        let left = Ability::ALL[i];
        let right = Ability::ALL[i + 3];
        Row::new([
            Cell::from(format!(
                "{} {}",
                marker(saves.contains(&left)),
                abbreviation(left)
            )),
            right_aligned(signed(saving_throw(character, scores, left))),
            Cell::from(format!(
                "{} {}",
                marker(saves.contains(&right)),
                abbreviation(right)
            )),
            right_aligned(signed(saving_throw(character, scores, right))),
        ])
    });
    let widths = [
        Constraint::Length(5),
        Constraint::Length(3),
        Constraint::Length(5),
        Constraint::Length(3),
    ];
    let table = Table::new(rows, widths)
        .column_spacing(2)
        .block(block(" Saving throws "));
    Widget::render(table, area, buf);
}

fn render_skills(area: Rect, buf: &mut Buffer, character: &Character, scores: &AbilityScores) {
    let skills = &character.proficiencies.skills;
    let rows = Skill::ALL.into_iter().map(|skill| {
        Row::new([
            Cell::from(marker(skills.contains(&skill))),
            Cell::from(skill.name()),
            Cell::from(abbreviation(skill_ability(skill))).fg(tailwind::SLATE.c400),
            right_aligned(signed(skill_modifier(character, scores, skill))),
        ])
    });
    let widths = [
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(3),
        Constraint::Length(3),
    ];
    let table = Table::new(rows, widths)
        .column_spacing(1)
        .block(block(" Skills "));
    Widget::render(table, area, buf);
}

fn render_senses(
    area: Rect,
    buf: &mut Buffer,
    catalog: &Catalog,
    character: &Character,
    scores: &AbilityScores,
) {
    let passive = |label: &'static str, skill: Skill| {
        Row::new([
            Cell::from(label),
            right_aligned(passive_score(character, scores, skill).to_string()),
        ])
    };
    let darkvision = darkvision(&character.race, &catalog.races)
        .map(|range| format!("{range} ft"))
        .unwrap_or_else(|| MISSING.to_string());

    let rows = [
        passive("Passive Perception", Skill::Perception),
        passive("Passive Investigation", Skill::Investigation),
        passive("Passive Insight", Skill::Insight),
        Row::new([Cell::from("Darkvision"), right_aligned(darkvision)]),
    ];
    let table =
        Table::new(rows, [Constraint::Fill(1), Constraint::Length(6)]).block(block(" Senses "));
    Widget::render(table, area, buf);
}

fn render_defenses(area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
    let defenses = racial_defenses(&character.race, &catalog.races);
    let lines: Vec<Line<'_>> = if defenses.is_empty() {
        vec![Line::from("None").dim()]
    } else {
        defenses
            .iter()
            .map(|defense| match defense {
                Defense::Resistance(kind) => Line::from(format!("Resistant to {kind}")),
                Defense::SaveAdvantage(against) => {
                    Line::from(format!("Advantage on saves vs {against}"))
                }
                Defense::Immunity(against) => Line::from(format!("Immune to {against}")),
            })
            .collect()
    };
    Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(block(" Defenses "))
        .render(area, buf);
}

fn stat_row(
    label: &'static str,
    value: String,
    label2: &'static str,
    value2: String,
) -> Row<'static> {
    Row::new([
        Cell::from(label).fg(tailwind::SLATE.c400),
        right_aligned(value).bold(),
        Cell::from(label2).fg(tailwind::SLATE.c400),
        right_aligned(value2).bold(),
    ])
}

fn block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_set(symbols::border::PLAIN)
        .padding(Padding::horizontal(1))
        .border_style(tailwind::NEUTRAL.c700)
        .title(title.to_string())
}

fn right_aligned(text: String) -> Cell<'static> {
    Cell::from(Line::from(text).alignment(Alignment::Right))
}

fn marker(proficient: bool) -> &'static str {
    if proficient {
        PROFICIENT
    } else {
        NOT_PROFICIENT
    }
}

/// +2, +0, -1
fn signed(value: i64) -> String {
    format!("{value:+}")
}

fn abbreviation(ability: Ability) -> &'static str {
    match ability {
        Ability::Str => "STR",
        Ability::Dex => "DEX",
        Ability::Con => "CON",
        Ability::Int => "INT",
        Ability::Wis => "WIS",
        Ability::Cha => "CHA",
    }
}
