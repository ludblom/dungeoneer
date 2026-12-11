use std::time::{Duration, Instant};

use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::dice::{parse_dice, roll_terms};
use dungeoneer_types::character::Character;
use dungeoneer_types::dice::{DiceTerm, RollResult};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, style::palette::tailwind, widgets::*};

use crate::message::MESSAGE_DURATION;
use crate::tabs::inventory::{centered, tab_block};
use crate::tabs::overview::{change_hit_points, HitPointAction};
use dungeoneer_api::character::ability_scores;
use dungeoneer_api::character::hit_points::{death_save, max_hit_points};
use dungeoneer_api::character::money::change_coins;
use dungeoneer_api::character::rest::{long_rest, short_rest};
use dungeoneer_api::dice::roll_d20;
use dungeoneer_types::character::hit_points::DeathSaveOutcome;
use dungeoneer_types::character::money::CoinUnit;

pub struct CommandContext<'a> {
    pub catalog: &'a Catalog,
    pub character: &'a mut Character,
}

struct Command {
    names: &'static [&'static str],
    usage: &'static str,
    run: fn(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String>,
}

enum Output {
    Message(Line<'static>),
    Help,
    Quit,
}

const COMMANDS: &[Command] = &[
    Command {
        names: &["CurrencyPlatinum", "pp"],
        usage: "CurrencyPlatinum -5",
        run: |args, ctx| modify_currency(CoinUnit::Pp, "CurrencyPlatinum", args, ctx),
    },
    Command {
        names: &["CurrencyGold", "gp"],
        usage: "CurrencyGold -5",
        run: |args, ctx| modify_currency(CoinUnit::Gp, "CurrencyGold", args, ctx),
    },
    Command {
        names: &["CurrencyElectrum", "ep"],
        usage: "CurrencyElectrum -5",
        run: |args, ctx| modify_currency(CoinUnit::Ep, "CurrencyElectrum", args, ctx),
    },
    Command {
        names: &["CurrencySilver", "sp"],
        usage: "CurrencySilver -5",
        run: |args, ctx| modify_currency(CoinUnit::Sp, "CurrencySilver", args, ctx),
    },
    Command {
        names: &["CurrencyCopper", "cp"],
        usage: "CurrencyCopper -5",
        run: |args, ctx| modify_currency(CoinUnit::Cp, "CurrencyCopper", args, ctx),
    },
    Command {
        names: &["Roll", "r"],
        usage: "Roll 4d6 2d8 +3",
        run: roll,
    },
    Command {
        names: &["Damage"],
        usage: "Damage 12",
        run: damage,
    },
    Command {
        names: &["Heal"],
        usage: "Heal 5",
        run: heal,
    },
    Command {
        names: &["Temp"],
        usage: "Temp 8",
        run: temp,
    },
    Command {
        names: &["DeathRoll"],
        usage: "DeathRoll  or  DeathRoll 14",
        run: death_roll,
    },
    Command {
        names: &["LongRest"],
        usage: "LongRest",
        run: long_rest_command,
    },
    Command {
        names: &["ShortRest"],
        usage: "ShortRest",
        run: short_rest_command,
    },
    Command {
        names: &["Help"],
        usage: "Help",
        run: help,
    },
    Command {
        names: &["Quit", "q"],
        usage: "Quit",
        run: quit,
    },
];

pub enum CommandAction {
    Quit,
}

#[derive(Default)]
pub struct CommandLine {
    input: Option<String>,
    completion: Option<Completion>,
    message: Option<Line<'static>>,
    shown_at: Option<Instant>,
    help: Option<HelpPopup>,
}

/// The scrollable list of commands that `:Help` opens.
#[derive(Default)]
struct HelpPopup {
    scroll: usize,
    /// How many rows fit in the popup, as of the last render.
    visible: usize,
}

const HELP_POPUP_HELP: &str = "↑/↓ scroll · PgUp/PgDn page · Esc close";

struct Completion {
    typed: String,
    matches: Vec<&'static str>,
    selected: Option<usize>,
}

impl CommandLine {
    pub fn is_active(&self) -> bool {
        self.input.is_some() || self.help.is_some()
    }

    pub fn open(&mut self) {
        self.input = Some(String::new());
    }

    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        context: &mut CommandContext<'_>,
    ) -> Option<CommandAction> {
        if let Some(help) = &mut self.help {
            if help.handle_key(key) {
                self.help = None;
            }
            return None;
        }
        self.input.as_ref()?;
        match key.code {
            KeyCode::Tab => return self.complete(true),
            KeyCode::BackTab => return self.complete(false),
            KeyCode::Enter if self.selected_completion().is_some() => {
                let name = self.selected_completion().unwrap_or_default();
                self.input = Some(format!("{name} "));
                self.completion = None;
                return None;
            }
            _ => self.completion = None,
        }

        let input = self.input.as_mut()?;
        match key.code {
            KeyCode::Esc => self.input = None,
            KeyCode::Backspace if input.is_empty() => self.input = None,
            KeyCode::Backspace => {
                input.pop();
            }
            KeyCode::Enter => {
                let line = self.input.take().unwrap_or_default();
                return self.run(&line, context);
            }
            KeyCode::Char(c) => input.push(c),
            _ => {}
        }
        None
    }

    fn selected_completion(&self) -> Option<&'static str> {
        let completion = self.completion.as_ref()?;
        Some(completion.matches[completion.selected?])
    }

    fn complete(&mut self, forward: bool) -> Option<CommandAction> {
        let input = self.input.as_mut()?;

        if let Some(completion) = &mut self.completion {
            let count = completion.matches.len();
            if count < 2 {
                return None;
            }
            completion.selected = match (completion.selected, forward) {
                (None, true) => Some(0),
                (None, false) => Some(count - 1),
                (Some(i), true) if i + 1 < count => Some(i + 1),
                (Some(i), false) if i > 0 => Some(i - 1),
                _ => None,
            };
            *input = match completion.selected {
                Some(i) => completion.matches[i].to_string(),
                None => completion.typed.clone(),
            };
            return None;
        }

        if input.contains(char::is_whitespace) {
            return None;
        }
        let matches = matching_commands(input);
        match matches.as_slice() {
            [name] => *input = format!("{name} "),
            _ => {
                if let Some(prefix) = common_prefix(&matches) {
                    if prefix.len() >= input.len() {
                        *input = prefix;
                    }
                }
                self.completion = Some(Completion {
                    typed: input.clone(),
                    matches,
                    selected: None,
                });
            }
        }
        None
    }

    fn run(&mut self, line: &str, context: &mut CommandContext<'_>) -> Option<CommandAction> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let (name, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let Some(command) = find_command(name) else {
            self.show(error_line(format!("Not a command: {name}")));
            return None;
        };
        match (command.run)(args.trim(), context) {
            Ok(Output::Message(message)) => self.show(message),
            Ok(Output::Help) => {
                self.message = None;
                self.shown_at = None;
                self.help = Some(HelpPopup::default());
            }
            Ok(Output::Quit) => return Some(CommandAction::Quit),
            Err(error) => self.show(error_line(error)),
        }
        None
    }

    fn show(&mut self, message: Line<'static>) {
        self.message = Some(message);
        self.shown_at = Some(Instant::now());
    }

    /// How long until the current message should disappear, if one is shown.
    pub fn message_time_left(&self) -> Option<Duration> {
        self.shown_at
            .map(|shown| MESSAGE_DURATION.saturating_sub(shown.elapsed()))
    }

    /// Removes the message once it has been shown for `MESSAGE_DURATION`.
    pub fn clear_expired_message(&mut self) {
        if self.message_time_left() == Some(Duration::ZERO) {
            self.message = None;
            self.shown_at = None;
        }
    }

    pub fn render(&mut self, area: Rect, above: Rect, buf: &mut Buffer) -> Option<Position> {
        if let Some(help) = &mut self.help {
            help.render(above, buf);
        }
        if let Some(completion) = &self.completion {
            completion.render(area, above, buf);
        }
        if let Some(input) = &self.input {
            Line::from(format!(":{input}")).render(area, buf);
            let x = area.x + 1 + input.chars().count() as u16;
            return Some(Position::new(x.min(area.right().saturating_sub(1)), area.y));
        }
        if let Some(message) = &self.message {
            message.clone().render(area, buf);
        }
        None
    }
}

impl HelpPopup {
    /// Scrolls the list. Returns true when the popup should close.
    fn handle_key(&mut self, key: KeyEvent) -> bool {
        let page = self.visible.max(1);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => return true,
            KeyCode::Up | KeyCode::Char('k') => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.scroll += 1,
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(page),
            KeyCode::PageDown => self.scroll += page,
            KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.scroll = usize::MAX,
            _ => {}
        }
        self.clamp();
        false
    }

    /// Keeps the last command at the bottom instead of scrolling past it.
    fn clamp(&mut self) {
        self.scroll = self
            .scroll
            .min(COMMANDS.len().saturating_sub(self.visible.max(1)));
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer) {
        use Constraint::*;
        let area = centered(area, 70, 70);
        Clear.render(area, buf);

        let block = tab_block(" Commands ");
        let inner = block.inner(area);
        block.render(area, buf);
        let [list_area, help_area] = Layout::vertical([Min(0), Length(1)]).areas(inner);

        self.visible = list_area.height as usize;
        self.clamp();

        let rows = COMMANDS.iter().skip(self.scroll).map(|command| {
            let name = command.names[0];
            let short = command.names[1..].join(", ");
            Row::new([
                Cell::from(name).bold(),
                Cell::from(short).fg(tailwind::SLATE.c400),
                Cell::from(format!(":{}", command.usage)).dim(),
            ])
        });
        Widget::render(
            Table::new(rows, [Length(18), Length(6), Fill(1)]),
            list_area,
            buf,
        );

        let more = if self.scroll + self.visible < COMMANDS.len() {
            "  ↓ more"
        } else {
            ""
        };
        Line::from(format!("{HELP_POPUP_HELP}{more}"))
            .dim()
            .render(help_area, buf);
    }
}

impl Completion {
    fn render(&self, area: Rect, above: Rect, buf: &mut Buffer) {
        let lines: Vec<Line<'_>> = if self.matches.is_empty() {
            vec![Line::from("No matching command").fg(tailwind::RED.c400)]
        } else {
            self.matches
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    let line = Line::from(format!(" {name} "));
                    if Some(i) == self.selected {
                        line.reversed()
                    } else {
                        line
                    }
                })
                .collect()
        };
        let width = lines.iter().map(Line::width).max().unwrap_or(0) as u16 + 2;
        let height = lines.len() as u16 + 2;
        let popup = Rect {
            x: area.x,
            y: area.y.saturating_sub(height).max(above.y),
            width: width.min(area.width),
            height: height.min(above.height),
        };
        Clear.render(popup, buf);
        Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(tailwind::NEUTRAL.c700),
            )
            .render(popup, buf);
    }
}

fn find_command(name: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| {
        command
            .names
            .iter()
            .any(|known| known.eq_ignore_ascii_case(name))
    })
}

fn matching_commands(typed: &str) -> Vec<&'static str> {
    let typed = typed.to_lowercase();
    COMMANDS
        .iter()
        .map(|command| command.names[0])
        .filter(|name| name.to_lowercase().starts_with(&typed))
        .collect()
}

fn common_prefix(names: &[&str]) -> Option<String> {
    let (first, rest) = names.split_first()?;
    let length = first
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .take_while(|&end| {
            rest.iter().all(|name| {
                name.get(..end)
                    .is_some_and(|start| start.eq_ignore_ascii_case(&first[..end]))
            })
        })
        .last()
        .unwrap_or(0);
    Some(first[..length].to_string())
}

fn error_line(message: String) -> Line<'static> {
    Line::from(message).fg(tailwind::RED.c400)
}

fn modify_currency(
    unit: CoinUnit,
    name: &str,
    args: &str,
    context: &mut CommandContext<'_>,
) -> Result<Output, String> {
    let amount = args
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("{name}: expected an amount, e.g. :{name} +5 or :{name} -5"))?;
    let total = change_coins(&mut context.character.wallet, unit, amount)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(Output::Message(Line::from(format!(
        "{name}: you now have {total}"
    ))))
}

fn roll(args: &str, _context: &mut CommandContext<'_>) -> Result<Output, String> {
    let terms = parse_dice(args).map_err(|e| format!("Roll: {e}"))?;
    Ok(Output::Message(roll_line(&roll_terms(&terms))))
}

fn damage(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    hit_points(HitPointAction::Damage, "Damage", args, context)
}

fn heal(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    hit_points(HitPointAction::Heal, "Heal", args, context)
}

fn temp(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    hit_points(HitPointAction::Temporary, "Temp", args, context)
}

fn hit_points(
    action: HitPointAction,
    name: &str,
    args: &str,
    context: &mut CommandContext<'_>,
) -> Result<Output, String> {
    let amount = args
        .parse::<u32>()
        .ok()
        .filter(|amount| *amount <= 9999)
        .ok_or_else(|| format!("{name}: expected an amount, e.g. :{name} 12"))?;
    let message = change_hit_points(action, amount, context.catalog, context.character)?;
    Ok(Output::Message(Line::from(message)))
}

fn death_roll(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    let roll = match args.trim() {
        "" => roll_d20(),
        typed => typed
            .parse::<i64>()
            .map_err(|_| "DeathRoll: expected a d20 roll, e.g. :DeathRoll 14".to_string())?,
    };
    let catalog = context.catalog;
    let character = &mut *context.character;
    let scores = ability_scores(character, &catalog.races, &catalog.classes)
        .unwrap_or(character.base_scores);
    let max = max_hit_points(character, &catalog.races, &catalog.classes, &scores)
        .map_err(|_| "DeathRoll: max HP is unknown, check the class in the save file")?;
    let hit_points = &mut character.hit_points;
    let outcome = death_save(hit_points, roll, max).map_err(|e| format!("DeathRoll: {e}"))?;
    let saves = hit_points.death_saves;
    let message = match outcome {
        DeathSaveOutcome::BackOnYourFeet => {
            "DeathRoll: natural 20! You are back with 1 HP".to_string()
        }
        DeathSaveOutcome::Success if saves.successes >= 3 => {
            format!("DeathRoll: rolled {roll}, success, you are stable")
        }
        DeathSaveOutcome::Success => {
            format!("DeathRoll: rolled {roll}, success ({}/3)", saves.successes)
        }
        _ if saves.failures >= 3 => format!("DeathRoll: rolled {roll}, you are dead"),
        DeathSaveOutcome::TwoFailures => {
            format!("DeathRoll: natural 1, two failures ({}/3)", saves.failures)
        }
        DeathSaveOutcome::Failure => {
            format!("DeathRoll: rolled {roll}, failure ({}/3)", saves.failures)
        }
    };
    Ok(Output::Message(Line::from(message)))
}

fn long_rest_command(_args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    long_rest(context.character);
    Ok(Output::Message(Line::from(
        "Long rest: hit points, spell slots and resources restored",
    )))
}

fn short_rest_command(_args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    let catalog = context.catalog;
    let scores = ability_scores(context.character, &catalog.races, &catalog.classes)
        .unwrap_or(context.character.base_scores);
    let restored = short_rest(context.character, &catalog.races, &catalog.classes, &scores);
    let message = if restored.is_empty() {
        "Short rest: pact magic slots restored".to_string()
    } else {
        format!(
            "Short rest: restored {} and pact magic slots",
            restored.join(", ")
        )
    };
    Ok(Output::Message(Line::from(message)))
}

fn help(_args: &str, _context: &mut CommandContext<'_>) -> Result<Output, String> {
    Ok(Output::Help)
}

fn quit(_args: &str, _context: &mut CommandContext<'_>) -> Result<Output, String> {
    Ok(Output::Quit)
}

fn roll_line(result: &RollResult) -> Line<'static> {
    let details: Vec<String> = result
        .terms
        .iter()
        .map(|rolled| match rolled.term {
            DiceTerm::Dice { count, die } => {
                let rolls: Vec<String> = rolled.rolls.iter().map(i64::to_string).collect();
                format!("{count}d{}: {}", die.sides(), rolls.join(" "))
            }
            DiceTerm::Modifier(value) => format!("{value:+}"),
        })
        .collect();
    Line::from(vec![
        format!("={}", result.total).bold(),
        format!("   {}", details.join(" · ")).dim(),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

    fn type_keys(line: &mut CommandLine, keys: &[KeyCode]) {
        let catalog = Catalog::load().unwrap();
        let mut character = Character::default();
        let mut context = CommandContext {
            catalog: &catalog,
            character: &mut character,
        };
        for &code in keys {
            line.handle_key(KeyEvent::new(code, KeyModifiers::NONE), &mut context);
        }
    }

    fn opened() -> CommandLine {
        let mut line = CommandLine::default();
        line.open();
        line
    }

    fn shown(line: &CommandLine) -> Vec<&'static str> {
        line.completion
            .as_ref()
            .map(|c| c.matches.clone())
            .unwrap_or_default()
    }

    #[test]
    fn tab_on_empty_lists_every_command() {
        let mut line = opened();
        type_keys(&mut line, &[KeyCode::Tab]);
        assert_eq!(
            shown(&line),
            [
                "CurrencyPlatinum",
                "CurrencyGold",
                "CurrencyElectrum",
                "CurrencySilver",
                "CurrencyCopper",
                "Roll",
                "Damage",
                "Heal",
                "Temp",
                "DeathRoll",
                "LongRest",
                "ShortRest",
                "Help",
                "Quit"
            ]
        );
        assert_eq!(line.input.as_deref(), Some(""));
    }

    #[test]
    fn single_match_completes_and_closes() {
        let mut line = opened();
        type_keys(&mut line, &[KeyCode::Char('r'), KeyCode::Tab]);
        assert_eq!(line.input.as_deref(), Some("Roll "));
        assert!(line.completion.is_none());
    }

    #[test]
    fn several_matches_complete_the_common_start() {
        let mut line = opened();
        type_keys(&mut line, &[KeyCode::Char('h'), KeyCode::Tab]);
        assert_eq!(line.input.as_deref(), Some("He"));
        assert_eq!(shown(&line), ["Heal", "Help"]);
    }

    #[test]
    fn tab_cycles_and_enter_selects() {
        let mut line = opened();
        type_keys(&mut line, &[KeyCode::Char('h'), KeyCode::Tab, KeyCode::Tab]);
        assert_eq!(line.input.as_deref(), Some("Heal"));
        type_keys(&mut line, &[KeyCode::Tab]);
        assert_eq!(line.input.as_deref(), Some("Help"));
        type_keys(&mut line, &[KeyCode::Tab]);
        assert_eq!(line.input.as_deref(), Some("He"));
        type_keys(&mut line, &[KeyCode::BackTab]);
        assert_eq!(line.input.as_deref(), Some("Help"));
        type_keys(&mut line, &[KeyCode::Enter]);
        assert_eq!(line.input.as_deref(), Some("Help "));
        assert!(line.completion.is_none());
        assert!(line.message.is_none());
    }

    #[test]
    fn help_opens_a_popup_that_scrolls_and_closes_on_esc() {
        let mut line = opened();
        let keys: Vec<KeyCode> = "Help".chars().map(KeyCode::Char).collect();
        type_keys(&mut line, &keys);
        type_keys(&mut line, &[KeyCode::Enter]);
        assert!(line.help.is_some());
        assert!(line.is_active());
        assert!(line.message.is_none());

        line.help.as_mut().unwrap().visible = 4;
        type_keys(&mut line, &[KeyCode::Down, KeyCode::Down]);
        assert_eq!(line.help.as_ref().unwrap().scroll, 2);
        type_keys(&mut line, &[KeyCode::End]);
        assert_eq!(line.help.as_ref().unwrap().scroll, COMMANDS.len() - 4);
        type_keys(&mut line, &[KeyCode::Up]);
        assert_eq!(line.help.as_ref().unwrap().scroll, COMMANDS.len() - 5);

        type_keys(&mut line, &[KeyCode::Esc]);
        assert!(line.help.is_none());
        assert!(!line.is_active());
    }

    #[test]
    fn no_match_shows_an_empty_box() {
        let mut line = opened();
        type_keys(&mut line, &[KeyCode::Char('x'), KeyCode::Tab]);
        assert_eq!(line.input.as_deref(), Some("x"));
        assert!(line.completion.as_ref().unwrap().matches.is_empty());
        type_keys(&mut line, &[KeyCode::Backspace]);
        assert!(line.completion.is_none());
    }

    #[test]
    fn names_ignore_case() {
        assert!(find_command("ROLL").is_some());
        assert!(find_command("r").is_some());
        assert!(find_command("Q").is_some());
        assert_eq!(common_prefix(&["Roll", "Rolp"]).as_deref(), Some("Rol"));
        assert_eq!(common_prefix(&["Heal", "Help"]).as_deref(), Some("He"));
        assert_eq!(common_prefix(&["Roll", "Quit"]).as_deref(), Some(""));
    }
}
