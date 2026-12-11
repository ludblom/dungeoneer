use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::character::background::{background_feature, background_name};
use dungeoneer_api::character::class::{class_name, starting_class};
use dungeoneer_api::character::{proficiencies, skill_sources};
use dungeoneer_types::character::skill::SkillFrom;
use dungeoneer_types::character::Character;
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::tabs::inventory::tab_block;
use crate::tabs::overview::{abbreviation, proficiency_problem};

const HELP: &str = ": command · h/l tabs · q quit";

pub fn render(area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
    use Constraint::*;
    let [panels_area, help_area] = Layout::vertical([Min(0), Length(1)]).areas(area);
    let [background_area, proficiencies_area] =
        Layout::horizontal([Fill(1), Fill(1)]).areas(panels_area);
    render_background(background_area, buf, catalog, character);
    render_proficiencies(proficiencies_area, buf, catalog, character);
    Line::from(format!(" {HELP}")).dim().render(help_area, buf);
}

fn render_background(area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
    let lines = match &character.background {
        Some(background) => {
            let backgrounds = &catalog.backgrounds;
            let mut lines = vec![Line::from(background_name(background, backgrounds)).bold()];
            match background_feature(background, backgrounds) {
                Ok(Some(feature)) => {
                    lines.push(Line::default());
                    lines.push(Line::from(feature.name.clone()).fg(tailwind::SLATE.c400));
                    lines.extend(feature.desc.iter().map(|text| Line::from(text.clone())));
                }
                Ok(None) => {}
                Err(error) => {
                    lines.push(Line::default());
                    lines.push(Line::from(error.to_string()).fg(tailwind::AMBER.c400));
                }
            }
            lines
        }
        None => vec![
            Line::from("None").dim(),
            Line::default(),
            Line::from("Add \"background\" to the save file").dim(),
        ],
    };
    Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(tab_block(" Background "))
        .render(area, buf);
}

fn render_proficiencies(area: Rect, buf: &mut Buffer, catalog: &Catalog, character: &Character) {
    let block = tab_block(" Proficiencies ");
    let sources = match skill_sources(
        character,
        &catalog.races,
        &catalog.backgrounds,
        &catalog.classes,
    ) {
        Ok(sources) => sources,
        Err(error) => {
            Paragraph::new(Line::from(proficiency_problem(&error)).fg(tailwind::AMBER.c400))
                .wrap(Wrap { trim: false })
                .block(block)
                .render(area, buf);
            return;
        }
    };
    let label = |text: &'static str| Cell::from(text).fg(tailwind::SLATE.c400);
    let mut rows: Vec<Row<'_>> = sources
        .iter()
        .map(|(skill, from)| Row::new([Cell::from(skill.name()), from_cell(from)]))
        .collect();
    if rows.is_empty() {
        rows.push(Row::new([Cell::from("No skills").dim()]));
    }
    if let (Ok(found), Ok(starting)) = (
        proficiencies(
            character,
            &catalog.races,
            &catalog.backgrounds,
            &catalog.classes,
        ),
        starting_class(character),
    ) {
        let saves: Vec<&str> = found
            .saving_throws
            .iter()
            .map(|a| abbreviation(*a))
            .collect();
        rows.push(Row::new([""]));
        rows.push(Row::new([
            label("Saving throws"),
            Cell::from(Line::from(vec![
                Span::from(format!("{}  ", saves.join(", "))),
                Span::from(format!("Class: {}", class_name(starting, &catalog.classes)))
                    .fg(tailwind::SLATE.c400),
            ])),
        ]));
    }
    let table = Table::new(rows, [Constraint::Length(15), Constraint::Fill(1)])
        .column_spacing(2)
        .block(block);
    Widget::render(table, area, buf);
}

fn from_cell(from: &SkillFrom) -> Cell<'static> {
    let text = match from {
        SkillFrom::Race(name) => format!("Race: {name}"),
        SkillFrom::Background(name) => format!("Background: {name}"),
        SkillFrom::Class(name) => format!("Class: {name}"),
    };
    Cell::from(text).fg(tailwind::SLATE.c400)
}
