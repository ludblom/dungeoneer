use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::character::ability::ability_modifier;
use dungeoneer_api::character::class::{class_name, selected_subclass, subclass_name, ClassError};
use dungeoneer_api::character::hit_points::{
    current_hit_points, death_state, gain_temporary, heal, max_hit_points, take_damage,
};
use dungeoneer_api::character::race::{darkvision, race_name, racial_defenses};
use dungeoneer_api::character::skill::{passive_score, skill_ability, skill_modifier};
use dungeoneer_api::character::{
    ability_scores, armor_class, character_level, initiative, proficiencies, proficiency_bonus,
    saving_throw, walking_speed, ProficiencyError, ScoreError,
};
use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::defense::Defense;
use dungeoneer_types::character::hit_points::{DeathSaves, DeathState};
use dungeoneer_types::character::skill::Skill;
use dungeoneer_types::character::Character;
use dungeoneer_types::character::Proficiencies;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::message::TimedMessage;

const HELP: &str = "- damage · + heal · t temp HP · : command · h/l tabs · q quit";
const POPUP_HELP: &str = "type a number · Enter apply · Esc cancel";
const MISSING: &str = "—";
const PROFICIENT: &str = "●";
const NOT_PROFICIENT: &str = "○";

#[derive(Default)]
pub struct OverviewTab {
    popup: Option<HitPointPopup>,
    pub(crate) message: TimedMessage,
}

struct HitPointPopup {
    action: HitPointAction,
    amount: String,
}

#[derive(Clone, Copy)]
pub enum HitPointAction {
    Damage,
    Heal,
    Temporary,
}

impl HitPointAction {
    fn title(self) -> &'static str {
        match self {
            HitPointAction::Damage => " Damage ",
            HitPointAction::Heal => " Heal ",
            HitPointAction::Temporary => " Temporary HP ",
        }
    }
}

impl OverviewTab {
    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        catalog: &Catalog,
        character: &mut Character,
    ) -> bool {
        self.message.clear();

        if let Some(mut popup) = self.popup.take() {
            match key.code {
                KeyCode::Esc => {}
                KeyCode::Enter => self.apply(&popup, catalog, character),
                KeyCode::Backspace => {
                    popup.amount.pop();
                    self.popup = Some(popup);
                }
                KeyCode::Char(c) if c.is_ascii_digit() && popup.amount.len() < 4 => {
                    popup.amount.push(c);
                    self.popup = Some(popup);
                }
                _ => self.popup = Some(popup),
            }
            return true;
        }

        let action = match key.code {
            KeyCode::Char('-') => HitPointAction::Damage,
            KeyCode::Char('+') | KeyCode::Char('=') => HitPointAction::Heal,
            KeyCode::Char('t') => HitPointAction::Temporary,
            _ => return false,
        };
        self.popup = Some(HitPointPopup {
            action,
            amount: String::new(),
        });
        true
    }

    fn apply(&mut self, popup: &HitPointPopup, catalog: &Catalog, character: &mut Character) {
        let Ok(amount) = popup.amount.parse::<u32>() else {
            return;
        };
        self.message.show(
            change_hit_points(popup.action, amount, catalog, character).unwrap_or_else(|e| e),
        );
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
        use Constraint::*;
        let [main_area, help_area] = Layout::vertical([Min(0), Length(1)]).areas(area);
        render(main_area, buf, catalog, character);

        match self.message.text() {
            Some(message) => Line::from(format!(" {message}"))
                .fg(tailwind::AMBER.c400)
                .render(help_area, buf),
            None => Line::from(format!(" {HELP}")).dim().render(help_area, buf),
        }

        if let Some(popup) = &self.popup {
            popup.render(area, buf);
        }
    }
}

pub fn change_hit_points(
    action: HitPointAction,
    amount: u32,
    catalog: &Catalog,
    character: &mut Character,
) -> Result<String, String> {
    let scores = ability_scores(character, &catalog.races, &catalog.classes)
        .unwrap_or(character.base_scores);
    let max = max_hit_points(character, &catalog.races, &catalog.classes, &scores)
        .map_err(|_| "Max HP is unknown, check the class in the save file".to_string())?;
    let hit_points = &mut character.hit_points;
    Ok(match action {
        HitPointAction::Damage => {
            let was_dying = death_state(hit_points, max).is_some();
            take_damage(hit_points, amount, max);
            match death_state(hit_points, max) {
                Some(DeathState::Dead) => format!("Took {amount} damage, you are dead"),
                Some(DeathState::Dying(saves)) if was_dying => format!(
                    "Took {amount} damage, death save failures: {}/3",
                    saves.failures
                ),
                Some(_) => format!("Took {amount} damage, you are down! Roll with :DeathRoll"),
                None => format!("Took {amount} damage"),
            }
        }
        HitPointAction::Heal => {
            heal(hit_points, amount, max);
            format!("Healed {amount} HP")
        }
        HitPointAction::Temporary => {
            let before = hit_points.temporary;
            gain_temporary(hit_points, amount);
            if hit_points.temporary == amount {
                format!("Gained {amount} temporary HP")
            } else {
                format!("Kept {before} temporary HP, they don't stack")
            }
        }
    })
}

impl HitPointPopup {
    fn render(&self, area: Rect, buf: &mut Buffer) {
        let width = 44.min(area.width);
        let height = 5.min(area.height);
        let popup_area = Rect {
            x: area.x + (area.width - width) / 2,
            y: area.y + (area.height - height) / 2,
            width,
            height,
        };
        Clear.render(popup_area, buf);
        let block = block(self.action.title());
        let inner = block.inner(popup_area);
        block.render(popup_area, buf);
        let lines = vec![
            Line::from(vec![
                "Amount: ".bold(),
                Span::from(self.amount.as_str()),
                "_".slow_blink(),
            ]),
            Line::default(),
            Line::from(POPUP_HELP).dim(),
        ];
        Paragraph::new(lines).render(inner, buf);
    }
}

fn render(area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
    use Constraint::*;

    let scores = ability_scores(character, &catalog.races, &catalog.classes);
    let score_problem = match &scores {
        Ok(_) => None,
        Err(ScoreError::Race(_)) => Some("unknown race"),
        Err(ScoreError::Class(_)) => Some("too many ability score improvements"),
        Err(ScoreError::AboveMaximum(_)) => Some("ability score improvement above 20"),
    };
    let scores = scores.unwrap_or(character.base_scores);

    let proficiencies = proficiencies(
        character,
        &catalog.races,
        &catalog.backgrounds,
        &catalog.classes,
    );
    let class_problem = proficiencies.as_ref().err().map(proficiency_problem);
    let proficiencies = proficiencies.unwrap_or_default();

    let [top, bottom] = Layout::vertical([Length(5), Min(0)]).areas(area);
    let [abilities_area, combat_area] = Layout::horizontal([Min(0), Length(42)]).areas(top);
    let [saves_area, skills_area, right_area] =
        Layout::horizontal([Length(26), Length(36), Min(0)]).areas(bottom);
    let [senses_area, defenses_area] = Layout::vertical([Length(6), Min(0)]).areas(right_area);

    let class_names: Vec<String> = character
        .classes
        .iter()
        .map(|selection| {
            let mut name = format!(
                "{} {}",
                class_name(selection, &catalog.classes),
                selection.level
            );
            if let Some(subclass) = subclass_name(selection, &catalog.classes) {
                name.push_str(&format!(" ({subclass})"));
            }
            name
        })
        .collect();
    let mut title = format!(
        " {} · {} · {} ",
        character.name,
        race_name(&character.race, &catalog.races),
        class_names.join(" / "),
    );
    if character.classes.len() > 1 {
        title.push_str(&format!("· Level {} ", character_level(character)));
    }
    if let Some(problem) = score_problem {
        title.push_str(&format!("({problem}, showing base scores) "));
    }
    if let Some(problem) = class_problem {
        title.push_str(&format!("({problem}, no proficiencies) "));
    }
    if character
        .classes
        .iter()
        .any(|selection| selected_subclass(selection, &catalog.classes).is_err())
    {
        title.push_str("(invalid subclass) ");
    }

    render_abilities(abilities_area, buf, &title, &scores);
    render_combat(combat_area, buf, catalog, character, &scores);
    render_saves(saves_area, buf, catalog, character, &proficiencies, &scores);
    render_skills(skills_area, buf, character, &proficiencies, &scores);
    render_senses(
        senses_area,
        buf,
        catalog,
        character,
        &proficiencies,
        &scores,
    );
    render_defenses(defenses_area, buf, catalog, character);
}

pub(crate) fn proficiency_problem(error: &ProficiencyError) -> String {
    match error {
        ProficiencyError::Background(error) => error.to_string(),
        ProficiencyError::DuplicateSkill(skill) => {
            format!("{} proficiency comes from two places", skill.name())
        }
        ProficiencyError::Class(ClassError::NoClass) => "no class".to_string(),
        ProficiencyError::Class(ClassError::DuplicateClass(_)) => "same class twice".to_string(),
        ProficiencyError::Class(ClassError::UnknownClass(_)) => "unknown class".to_string(),
        ProficiencyError::Class(ClassError::WrongNumberOfChoices { expected, got }) => {
            format!("class skill_choices should have {expected} skills, found {got}")
        }
        ProficiencyError::Class(ClassError::InvalidChoice(skill)) => {
            format!("{} is not a class skill option", skill.name())
        }
        ProficiencyError::Class(ClassError::DuplicateChoice(skill)) => {
            format!("{} is in skill_choices twice", skill.name())
        }
        ProficiencyError::Class(_) => "invalid class".to_string(),
    }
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
    let ac = armor_class(character, &catalog.items, &catalog.classes, scores);
    let speed = walking_speed(character, &catalog.races, &catalog.items, scores)
        .map(|s| format!("{s} ft"))
        .unwrap_or_else(|| MISSING.to_string());

    let rows = [
        stat_row(
            "AC",
            ac.to_string(),
            "Prof. bonus",
            signed(proficiency_bonus(character_level(character))),
        ),
        Row::new([
            Cell::from(hit_point_label(catalog, character, scores)).fg(tailwind::SLATE.c400),
            hit_point_cell(catalog, character, scores),
            Cell::from("Initiative").fg(tailwind::SLATE.c400),
            right_aligned(signed(initiative(scores))).bold(),
        ]),
        stat_row(
            "Temp HP",
            match character.hit_points.temporary {
                0 => MISSING.to_string(),
                temporary => temporary.to_string(),
            },
            "Speed",
            speed,
        ),
    ];
    let widths = [
        Constraint::Length(7),
        Constraint::Length(9),
        Constraint::Length(11),
        Constraint::Length(5),
    ];
    let table = Table::new(rows, widths)
        .column_spacing(2)
        .block(block(" Combat "));
    Widget::render(table, area, buf);
}

fn render_saves(
    area: Rect,
    buf: &mut Buffer,
    catalog: &Catalog,
    character: &Character,
    proficiencies: &Proficiencies,
    scores: &AbilityScores,
) {
    let saves = &proficiencies.saving_throws;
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
            right_aligned(signed(saving_throw(
                character,
                &catalog.items,
                proficiencies,
                scores,
                left,
            ))),
            Cell::from(format!(
                "{} {}",
                marker(saves.contains(&right)),
                abbreviation(right)
            )),
            right_aligned(signed(saving_throw(
                character,
                &catalog.items,
                proficiencies,
                scores,
                right,
            ))),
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

fn render_skills(
    area: Rect,
    buf: &mut Buffer,
    character: &Character,
    proficiencies: &Proficiencies,
    scores: &AbilityScores,
) {
    let skills = &proficiencies.skills;
    let rows = Skill::ALL.into_iter().map(|skill| {
        Row::new([
            Cell::from(marker(skills.contains(&skill))),
            Cell::from(skill.name()),
            Cell::from(abbreviation(skill_ability(skill))).fg(tailwind::SLATE.c400),
            right_aligned(signed(skill_modifier(
                character,
                proficiencies,
                scores,
                skill,
            ))),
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
    proficiencies: &Proficiencies,
    scores: &AbilityScores,
) {
    let passive = |label: &'static str, skill: Skill| {
        Row::new([
            Cell::from(label),
            right_aligned(passive_score(character, proficiencies, scores, skill).to_string()),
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
                Defense::Resistance(kind) => defense_line("R", tailwind::BLUE.c600, kind.clone()),
                Defense::SaveAdvantage(against) => {
                    defense_line("A", tailwind::GREEN.c600, format!("saves vs {against}"))
                }
                Defense::Immunity(against) => {
                    defense_line("I", tailwind::AMBER.c600, against.clone())
                }
            })
            .collect()
    };
    Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(block(" Defenses "))
        .render(area, buf);
}

fn defense_line(letter: &'static str, color: Color, text: String) -> Line<'static> {
    Line::from(vec![
        format!(" {letter} ")
            .bold()
            .fg(tailwind::SLATE.c950)
            .bg(color),
        format!(" {text}").into(),
    ])
}

fn hit_point_label(
    catalog: &Catalog,
    character: &Character,
    scores: &AbilityScores,
) -> &'static str {
    let dying = max_hit_points(character, &catalog.races, &catalog.classes, scores)
        .ok()
        .and_then(|max| death_state(&character.hit_points, max))
        .is_some();
    if dying {
        "Death"
    } else {
        "HP"
    }
}

fn hit_point_cell(
    catalog: &Catalog,
    character: &Character,
    scores: &AbilityScores,
) -> Cell<'static> {
    let Ok(max) = max_hit_points(character, &catalog.races, &catalog.classes, scores) else {
        return right_aligned(format!("{MISSING} / {MISSING}"));
    };
    match death_state(&character.hit_points, max) {
        Some(DeathState::Dying(saves)) => return death_save_cell(saves),
        Some(DeathState::Stable) => {
            return right_aligned("Stable".to_string())
                .bold()
                .fg(tailwind::GREEN.c400)
        }
        Some(DeathState::Dead) => {
            return right_aligned("Dead".to_string())
                .bold()
                .fg(tailwind::RED.c500)
        }
        None => {}
    }
    let current = current_hit_points(&character.hit_points, max);
    let color = if current * 4 <= max {
        tailwind::RED.c400
    } else if current * 2 <= max {
        tailwind::AMBER.c400
    } else {
        tailwind::GREEN.c400
    };
    right_aligned(format!("{current}/{max}")).bold().fg(color)
}

fn death_save_cell(saves: DeathSaves) -> Cell<'static> {
    let marks = |count: u8, color: Color| {
        (0..3).map(move |i| {
            if i < count {
                PROFICIENT.fg(color)
            } else {
                NOT_PROFICIENT.fg(tailwind::SLATE.c500)
            }
        })
    };
    let mut spans: Vec<Span<'static>> = marks(saves.successes, tailwind::GREEN.c400).collect();
    spans.push(" ".into());
    spans.extend(marks(saves.failures, tailwind::RED.c400));
    Cell::from(Line::from(spans).right_aligned())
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
pub(crate) fn signed(value: i64) -> String {
    format!("{value:+}")
}

pub(crate) fn abbreviation(ability: Ability) -> &'static str {
    match ability {
        Ability::Str => "STR",
        Ability::Dex => "DEX",
        Ability::Con => "CON",
        Ability::Int => "INT",
        Ability::Wis => "WIS",
        Ability::Cha => "CHA",
    }
}
