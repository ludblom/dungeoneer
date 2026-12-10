use std::fmt;

use dungeoneer_types::dice::{AbilityRoll, DiceTerm, Dices, Die, RollResult, RolledTerm};

pub const MAX_DICE: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiceError {
    Empty,
    InvalidTerm(String),
    UnknownDie(u32),
    TooManyDice(u32),
}

impl fmt::Display for DiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiceError::Empty => write!(f, "nothing to roll, try e.g. 4d6"),
            DiceError::InvalidTerm(term) => write!(f, "'{term}' is not a dice roll like 2d6 or +3"),
            DiceError::UnknownDie(sides) => {
                let dice: Vec<String> =
                    Die::ALL.iter().map(|d| format!("d{}", d.sides())).collect();
                write!(f, "there is no d{sides}, use {}", dice.join(", "))
            }
            DiceError::TooManyDice(count) => {
                write!(f, "{count} dice is too many, at most {MAX_DICE} at once")
            }
        }
    }
}

impl std::error::Error for DiceError {}

pub fn parse_dice(expression: &str) -> Result<Vec<DiceTerm>, DiceError> {
    let terms = tokens(expression)
        .iter()
        .map(|token| parse_term(token))
        .collect::<Result<Vec<_>, _>>()?;
    if terms.is_empty() {
        return Err(DiceError::Empty);
    }
    let count: u32 = terms
        .iter()
        .map(|term| match term {
            DiceTerm::Dice { count, .. } => *count,
            DiceTerm::Modifier(_) => 0,
        })
        .sum();
    if count > MAX_DICE {
        return Err(DiceError::TooManyDice(count));
    }
    Ok(terms)
}

fn tokens(expression: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    for word in expression.split_whitespace() {
        let mut current = String::new();
        for c in word.chars() {
            let is_sign = c == '+' || c == '-';
            if is_sign && !current.is_empty() && current != "+" && current != "-" {
                tokens.push(std::mem::take(&mut current));
            }
            current.push(c);
        }
        tokens.push(current);
    }

    let mut merged: Vec<String> = Vec::new();
    for token in tokens {
        match merged.last_mut() {
            Some(last) if last == "+" || last == "-" => last.push_str(&token),
            _ => merged.push(token),
        }
    }
    merged
}

fn parse_term(token: &str) -> Result<DiceTerm, DiceError> {
    let invalid = || DiceError::InvalidTerm(token.to_string());
    let (negative, body) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token.strip_prefix('+').unwrap_or(token)),
    };
    match body.split_once(['d', 'D']) {
        Some((count, sides)) => {
            let count: u32 = if count.is_empty() {
                1
            } else {
                count.parse().map_err(|_| invalid())?
            };
            let sides: u32 = sides.parse().map_err(|_| invalid())?;
            if negative || count == 0 {
                return Err(invalid());
            }
            let die = Die::ALL
                .into_iter()
                .find(|die| die.sides() == sides)
                .ok_or(DiceError::UnknownDie(sides))?;
            Ok(DiceTerm::Dice { count, die })
        }
        None => {
            let value: u32 = body.parse().map_err(|_| invalid())?;
            let value = i64::from(value);
            Ok(DiceTerm::Modifier(if negative { -value } else { value }))
        }
    }
}

pub fn roll_terms(terms: &[DiceTerm]) -> RollResult {
    let terms: Vec<RolledTerm> = terms
        .iter()
        .map(|&term| RolledTerm {
            term,
            rolls: match term {
                DiceTerm::Dice { count, die } => (0..count).map(|_| roll(die)).collect(),
                DiceTerm::Modifier(_) => Vec::new(),
            },
        })
        .collect();
    let total = terms
        .iter()
        .map(|rolled| match rolled.term {
            DiceTerm::Dice { .. } => rolled.rolls.iter().sum(),
            DiceTerm::Modifier(value) => value,
        })
        .sum();
    RollResult { terms, total }
}

pub fn roll(die: Die) -> i64 {
    match die {
        Die::D4 => roll_d4(),
        Die::D6 => roll_d6(),
        Die::D8 => roll_d8(),
        Die::D10 => roll_d10(),
        Die::D12 => roll_d12(),
        Die::D20 => roll_d20(),
        Die::D100 => roll_d100(),
    }
}

pub fn roll_dices(dices: Dices) -> i64 {
    let d_four = match dices.d_four {
        Some(n) => (0..n).map(|_| roll_d4()).sum(),
        None => 0,
    };

    let d_six = match dices.d_six {
        Some(n) => (0..n).map(|_| roll_d6()).sum(),
        None => 0,
    };

    let d_eight = match dices.d_eight {
        Some(n) => (0..n).map(|_| roll_d8()).sum(),
        None => 0,
    };

    let d_ten = match dices.d_ten {
        Some(n) => (0..n).map(|_| roll_d10()).sum(),
        None => 0,
    };

    let d_twelve = match dices.d_twelve {
        Some(n) => (0..n).map(|_| roll_d12()).sum(),
        None => 0,
    };

    let d_twenty = match dices.d_twenty {
        Some(n) => (0..n).map(|_| roll_d20()).sum(),
        None => 0,
    };

    let d_hundred = match dices.d_hundred {
        Some(n) => (0..n).map(|_| roll_d100()).sum(),
        None => 0,
    };

    d_four + d_six + d_eight + d_ten + d_twelve + d_twenty + d_hundred
}

pub fn roll_d4() -> i64 {
    rand::random_range(1..=4)
}

pub fn roll_d6() -> i64 {
    rand::random_range(1..=6)
}

pub fn roll_d8() -> i64 {
    rand::random_range(1..=8)
}

pub fn roll_d10() -> i64 {
    rand::random_range(1..=10)
}

pub fn roll_d12() -> i64 {
    rand::random_range(1..=12)
}

pub fn roll_d20() -> i64 {
    rand::random_range(1..=20)
}

pub fn roll_d100() -> i64 {
    rand::random_range(1..=100)
}

pub fn ability_roll() -> AbilityRoll {
    let mut rolls: Vec<i64> = (0..4).map(|_| roll_d6()).collect();
    let lowest: i64 = *rolls.iter().min().unwrap();
    let mut i = 0;
    while i < rolls.len() {
        if rolls[i] == lowest {
            rolls.remove(i);
            break;
        }
        i += 1;
    }
    AbilityRoll {
        chosen_roll: rolls.clone(),
        sum: rolls.iter().sum(),
        removed_roll: lowest,
    }
}

#[cfg(test)]
mod tests {
    use dungeoneer_types::dice::AbilityRoll;

    use super::*;

    fn dice(count: u32, die: Die) -> DiceTerm {
        DiceTerm::Dice { count, die }
    }

    #[test]
    fn parses_dice_and_modifiers() {
        assert_eq!(parse_dice("4d4"), Ok(vec![dice(4, Die::D4)]));
        assert_eq!(
            parse_dice("5d4 2d100"),
            Ok(vec![dice(5, Die::D4), dice(2, Die::D100)])
        );
        assert_eq!(parse_dice("d20"), Ok(vec![dice(1, Die::D20)]));
        assert_eq!(
            parse_dice("1d20+5"),
            Ok(vec![dice(1, Die::D20), DiceTerm::Modifier(5)])
        );
        assert_eq!(
            parse_dice("2D6 + 3 - 1"),
            Ok(vec![
                dice(2, Die::D6),
                DiceTerm::Modifier(3),
                DiceTerm::Modifier(-1)
            ])
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(parse_dice(""), Err(DiceError::Empty));
        assert_eq!(parse_dice("   "), Err(DiceError::Empty));
        for bad in ["4x4", "0d6", "2d", "d", "-1d4", "abc", "+-3", "2d6+"] {
            assert!(
                matches!(parse_dice(bad), Err(DiceError::InvalidTerm(_))),
                "{bad}"
            );
        }
        assert_eq!(parse_dice("60d6 41d4"), Err(DiceError::TooManyDice(101)));
    }

    #[test]
    fn only_real_dice() {
        assert_eq!(parse_dice("d30"), Err(DiceError::UnknownDie(30)));
        assert_eq!(parse_dice("2d3"), Err(DiceError::UnknownDie(3)));
        assert_eq!(parse_dice("1d1000"), Err(DiceError::UnknownDie(1000)));
        assert_eq!(parse_dice("2d1"), Err(DiceError::UnknownDie(1)));
        assert_eq!(
            DiceError::UnknownDie(30).to_string(),
            "there is no d30, use d4, d6, d8, d10, d12, d20, d100"
        );
        for die in Die::ALL {
            let term = format!("d{}", die.sides());
            assert_eq!(parse_dice(&term), Ok(vec![dice(1, die)]));
        }
    }

    #[test]
    fn rolls_stay_within_the_dice() {
        let terms = parse_dice("5d4 2d100 +3").unwrap();
        for _ in 0..200 {
            let result = roll_terms(&terms);
            assert_eq!(result.terms[0].rolls.len(), 5);
            assert_eq!(result.terms[1].rolls.len(), 2);
            assert!(result.terms[2].rolls.is_empty());
            assert!(result.terms[0].rolls.iter().all(|r| (1..=4).contains(r)));
            assert!(result.terms[1].rolls.iter().all(|r| (1..=100).contains(r)));
            assert!((5 + 2 + 3..=20 + 200 + 3).contains(&result.total));
        }
    }

    #[test]
    fn test_ability_roll() {
        for _ in 1..400 {
            let roll: AbilityRoll = ability_roll();
            assert!(roll.sum <= 18);
            assert!(roll.chosen_roll.len() == 3);
        }
    }
}
