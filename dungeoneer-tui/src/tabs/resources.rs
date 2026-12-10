use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::character::ability_scores;
use dungeoneer_api::character::resources::{
    remaining, resources, restore_resource, use_resource, Recovery, Resource, ResourceError,
};
use dungeoneer_types::character::ability::AbilityScores;
use dungeoneer_types::character::Character;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::tabs::inventory::{centered, tab_block};

const HELP: &str =
    "j/k move · u use · r restore · U/R use/restore an amount · : command · h/l tabs · q quit";
const REST_HINT: &str = ":ShortRest restores short rest resources · :LongRest restores everything";
const MAX_DOTS: u32 = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Use,
    Restore,
}

struct AmountPopup {
    action: Action,
    index: String,
    name: String,
    amount: String,
}

#[derive(Default)]
pub struct ResourcesTab {
    table_state: TableState,
    popup: Option<AmountPopup>,
    message: Option<String>,
}

impl ResourcesTab {
    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        catalog: &Catalog,
        character: &mut Character,
    ) -> bool {
        self.message = None;
        let scores = scores(catalog, character);

        if let Some(mut popup) = self.popup.take() {
            match key.code {
                KeyCode::Esc => {}
                KeyCode::Enter => {
                    if let Ok(amount) = popup.amount.parse::<u32>() {
                        self.apply(
                            popup.action,
                            &popup.index,
                            &popup.name,
                            amount,
                            catalog,
                            character,
                        );
                    }
                }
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

        let all = resources(character, &catalog.races, &catalog.classes, &scores);
        let selected = clamp(self.table_state.selected(), all.len());
        let current = selected
            .and_then(|row| all.get(row))
            .map(|r| (r.index.clone(), r.name.clone()));
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => move_by(&mut self.table_state, all.len(), 1),
            KeyCode::Char('k') | KeyCode::Up => move_by(&mut self.table_state, all.len(), -1),
            KeyCode::Char('u') | KeyCode::Enter => {
                if let Some((index, name)) = current {
                    self.apply(Action::Use, &index, &name, 1, catalog, character);
                }
            }
            KeyCode::Char('r') => {
                if let Some((index, name)) = current {
                    self.apply(Action::Restore, &index, &name, 1, catalog, character);
                }
            }
            KeyCode::Char('U') | KeyCode::Char('R') => {
                if let Some((index, name)) = current {
                    let action = if key.code == KeyCode::Char('U') {
                        Action::Use
                    } else {
                        Action::Restore
                    };
                    self.popup = Some(AmountPopup {
                        action,
                        index,
                        name,
                        amount: String::new(),
                    });
                }
            }
            _ => return false,
        }
        true
    }

    fn apply(
        &mut self,
        action: Action,
        index: &str,
        name: &str,
        amount: u32,
        catalog: &Catalog,
        character: &mut Character,
    ) {
        let scores = scores(catalog, character);
        let (races, classes) = (&catalog.races, &catalog.classes);
        let result = match action {
            Action::Use => use_resource(character, races, classes, &scores, index, amount),
            Action::Restore => restore_resource(character, races, classes, &scores, index, amount),
        };
        let left = resources(character, races, classes, &scores)
            .iter()
            .find(|r| r.index == index)
            .and_then(remaining);
        let left = left.map_or_else(|| "unlimited".to_string(), |left| format!("{left} left"));
        self.message = Some(match (result, action) {
            (Ok(()), Action::Use) if amount == 1 => format!("Used {name} ({left})"),
            (Ok(()), Action::Use) => format!("Used {amount} {name} ({left})"),
            (Ok(()), Action::Restore) => format!("Restored {name} ({left})"),
            (Err(ResourceError::NotEnough { remaining, .. }), _) => {
                format!("Only {remaining} {name} left")
            }
            (Err(ResourceError::NoneUsed(_)), _) => format!("No {name} has been used"),
            (Err(e), _) => e.to_string(),
        });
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
        let all = resources(character, &catalog.races, &catalog.classes, &scores);
        let selected = clamp(self.table_state.selected(), all.len());
        self.table_state.select(selected);

        let [table_area, hint_area, help_area] =
            Layout::vertical([Min(0), Length(1), Length(1)]).areas(area);

        if all.is_empty() {
            Paragraph::new("No limited-use class or racial resources.".dim())
                .block(tab_block(" Resources "))
                .render(table_area, buf);
        } else {
            let rows = all.iter().map(resource_row);
            let table = Table::new(
                rows,
                [
                    Fill(2),
                    Length(16),
                    Length(14),
                    Length(7),
                    Length(11),
                    Fill(1),
                ],
            )
            .header(
                Row::new(
                    ["RESOURCE", "SOURCE", "USES", "LEFT", "RECOVERY", "DETAIL"].map(Cell::from),
                )
                .bold()
                .fg(tailwind::SLATE.c400),
            )
            .block(tab_block(" Resources "))
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");
            StatefulWidget::render(table, table_area, buf, &mut self.table_state);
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

        if let Some(popup) = &self.popup {
            let popup_area = centered(area, 40, 20);
            Clear.render(popup_area, buf);
            let verb = match popup.action {
                Action::Use => "Use",
                Action::Restore => "Restore",
            };
            Paragraph::new(vec![
                Line::from(vec![
                    "Amount: ".bold(),
                    Span::from(popup.amount.clone()),
                    "_".slow_blink(),
                ]),
                Line::default(),
                Line::from("Enter confirm · Esc cancel").dim(),
            ])
            .block(tab_block(&format!(" {verb} {} ", popup.name)))
            .render(popup_area, buf);
        }
    }
}

fn resource_row(resource: &Resource) -> Row<'static> {
    let (uses, left) = match resource.maximum {
        None => (Line::from("∞"), "∞".to_string()),
        Some(maximum) => {
            let left = maximum.saturating_sub(resource.used);
            let uses = if maximum <= MAX_DOTS {
                let dots = format!(
                    "{}{}",
                    "●".repeat(left as usize),
                    "○".repeat(resource.used as usize)
                );
                if left == 0 {
                    Line::from(dots).dim()
                } else {
                    Line::from(dots).fg(tailwind::SKY.c400)
                }
            } else {
                Line::default()
            };
            (uses, format!("{left}/{maximum}"))
        }
    };
    let recovery = match resource.recovery {
        Recovery::ShortRest => "short rest",
        Recovery::LongRest => "long rest",
    };
    Row::new([
        Cell::from(resource.name.clone()),
        Cell::from(resource.source.clone()),
        Cell::from(uses),
        Cell::from(left),
        Cell::from(recovery),
        Cell::from(resource.detail.clone().unwrap_or_default()),
    ])
}

fn scores(catalog: &Catalog, character: &Character) -> AbilityScores {
    ability_scores(character, &catalog.races, &catalog.classes).unwrap_or(character.base_scores)
}

fn clamp(selected: Option<usize>, len: usize) -> Option<usize> {
    (len > 0).then(|| selected.unwrap_or(0).min(len - 1))
}

fn move_by(state: &mut TableState, len: usize, step: isize) {
    if len == 0 {
        return;
    }
    let current = state.selected().unwrap_or(0).min(len - 1) as isize;
    state.select(Some((current + step).clamp(0, len as isize - 1) as usize));
}
