use dungeoneer_api::catalog::Catalog;
use dungeoneer_api::dice::{parse_dice, roll_terms};
use dungeoneer_types::character::Character;
use dungeoneer_types::dice::{DiceTerm, RollResult};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, style::palette::tailwind};

use crate::tabs::overview::{change_hit_points, HitPointAction};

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
    Quit,
}

const COMMANDS: &[Command] = &[
    Command {
        names: &["roll", "r"],
        usage: "Roll 4d6 2d8 +3",
        run: roll,
    },
    Command {
        names: &["damage"],
        usage: "damage 12",
        run: damage,
    },
    Command {
        names: &["heal"],
        usage: "heal 5",
        run: heal,
    },
    Command {
        names: &["temp"],
        usage: "temp 8",
        run: temp,
    },
    Command {
        names: &["help"],
        usage: "help",
        run: help,
    },
    Command {
        names: &["quit", "q"],
        usage: "quit",
        run: quit,
    },
];

pub enum CommandAction {
    Quit,
}

#[derive(Default)]
pub struct CommandLine {
    input: Option<String>,
    message: Option<Line<'static>>,
}

impl CommandLine {
    pub fn is_active(&self) -> bool {
        self.input.is_some()
    }

    pub fn open(&mut self) {
        self.input = Some(String::new());
    }

    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        context: &mut CommandContext<'_>,
    ) -> Option<CommandAction> {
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

    fn run(&mut self, line: &str, context: &mut CommandContext<'_>) -> Option<CommandAction> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let (name, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let Some(command) = find_command(name) else {
            self.message = Some(error_line(format!("Not a command: {name}")));
            return None;
        };
        match (command.run)(args.trim(), context) {
            Ok(Output::Message(message)) => self.message = Some(message),
            Ok(Output::Quit) => return Some(CommandAction::Quit),
            Err(error) => self.message = Some(error_line(error)),
        }
        None
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) -> Option<Position> {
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

fn find_command(name: &str) -> Option<&'static Command> {
    let name = name.to_lowercase();
    COMMANDS
        .iter()
        .find(|command| command.names.contains(&name.as_str()))
}

fn error_line(message: String) -> Line<'static> {
    Line::from(message).fg(tailwind::RED.c400)
}

fn roll(args: &str, _context: &mut CommandContext<'_>) -> Result<Output, String> {
    let terms = parse_dice(args).map_err(|e| format!("Roll: {e}"))?;
    Ok(Output::Message(roll_line(&roll_terms(&terms))))
}

fn damage(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    hit_points(HitPointAction::Damage, "damage", args, context)
}

fn heal(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    hit_points(HitPointAction::Heal, "heal", args, context)
}

fn temp(args: &str, context: &mut CommandContext<'_>) -> Result<Output, String> {
    hit_points(HitPointAction::Temporary, "temp", args, context)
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

fn help(_args: &str, _context: &mut CommandContext<'_>) -> Result<Output, String> {
    let usages: Vec<String> = COMMANDS
        .iter()
        .map(|command| format!(":{}", command.usage))
        .collect();
    Ok(Output::Message(Line::from(vec![
        "Commands: ".bold(),
        usages.join(" · ").into(),
    ])))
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
