use dungeoneer_types::ability::{Ability, AbilityBonus, AbilityScores};
use dungeoneer_types::race::RaceSelection;

use crate::catalog::RaceCatalog;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaceError {
    UnknownRace(String),
    UnknownSubrace(String),
    SubraceNotOfRace { subrace: String, race: String },
    WrongNumberOfChoices { expected: usize, got: usize },
    InvalidChoice(Ability),
    DuplicateChoice(Ability),
}

/// All ability bonuses a race selection gives: race + subrace + chosen bonuses.
/// Also checks that the selection is valid.
pub fn racial_ability_bonuses(
    selection: &RaceSelection,
    races: &RaceCatalog,
) -> Result<AbilityScores, RaceError> {
    let race = races
        .race(&selection.race)
        .ok_or_else(|| RaceError::UnknownRace(selection.race.clone()))?;

    let mut bonuses = AbilityScores::default();
    add_bonuses(&mut bonuses, &race.ability_bonuses);

    if let Some(index) = &selection.subrace {
        let subrace = races
            .subrace(index)
            .ok_or_else(|| RaceError::UnknownSubrace(index.clone()))?;
        if subrace.race.index != race.index {
            return Err(RaceError::SubraceNotOfRace {
                subrace: index.clone(),
                race: race.index.clone(),
            });
        }
        add_bonuses(&mut bonuses, &subrace.ability_bonuses);
    }

    let chosen = &selection.ability_bonus_choices;
    match &race.ability_bonus_options {
        None if chosen.is_empty() => {}
        None => {
            return Err(RaceError::WrongNumberOfChoices {
                expected: 0,
                got: chosen.len(),
            })
        }
        Some(options) => {
            if chosen.len() != options.choose {
                return Err(RaceError::WrongNumberOfChoices {
                    expected: options.choose,
                    got: chosen.len(),
                });
            }
            for (i, &ability) in chosen.iter().enumerate() {
                if chosen[..i].contains(&ability) {
                    return Err(RaceError::DuplicateChoice(ability));
                }
                let option = options
                    .from
                    .options
                    .iter()
                    .find(|o| o.ability == ability)
                    .ok_or(RaceError::InvalidChoice(ability))?;
                *bonuses.get_mut(ability) += option.bonus;
            }
        }
    }

    Ok(bonuses)
}

fn add_bonuses(scores: &mut AbilityScores, bonuses: &[AbilityBonus]) {
    for b in bonuses {
        *scores.get_mut(b.ability) += b.bonus;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abilities::{ability_modifier, add};

    fn catalog() -> RaceCatalog {
        RaceCatalog::load().unwrap()
    }

    fn selection(race: &str, subrace: Option<&str>, choices: &[Ability]) -> RaceSelection {
        RaceSelection {
            race: race.to_string(),
            subrace: subrace.map(str::to_string),
            ability_bonus_choices: choices.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn hill_dwarf_gets_con_and_wis() {
        let bonuses =
            racial_ability_bonuses(&selection("dwarf", Some("hill-dwarf"), &[]), &catalog())
                .unwrap();
        assert_eq!(bonuses.con, 2);
        assert_eq!(bonuses.wis, 1);
        assert_eq!(bonuses.str, 0);
    }

    #[test]
    fn human_gets_one_in_everything() {
        let bonuses = racial_ability_bonuses(&selection("human", None, &[]), &catalog()).unwrap();
        for ability in Ability::ALL {
            assert_eq!(bonuses.get(ability), 1);
        }
    }

    #[test]
    fn half_elf_choices() {
        let catalog = catalog();
        let bonuses = racial_ability_bonuses(
            &selection("half-elf", None, &[Ability::Str, Ability::Dex]),
            &catalog,
        )
        .unwrap();
        assert_eq!(bonuses.cha, 2);
        assert_eq!(bonuses.str, 1);
        assert_eq!(bonuses.dex, 1);

        // Must choose exactly two.
        assert_eq!(
            racial_ability_bonuses(&selection("half-elf", None, &[Ability::Str]), &catalog),
            Err(RaceError::WrongNumberOfChoices {
                expected: 2,
                got: 1
            })
        );
        // CHA is not one of the options (it already gets +2).
        assert_eq!(
            racial_ability_bonuses(
                &selection("half-elf", None, &[Ability::Str, Ability::Cha]),
                &catalog
            ),
            Err(RaceError::InvalidChoice(Ability::Cha))
        );
        // Same ability twice is not allowed.
        assert_eq!(
            racial_ability_bonuses(
                &selection("half-elf", None, &[Ability::Str, Ability::Str]),
                &catalog
            ),
            Err(RaceError::DuplicateChoice(Ability::Str))
        );
    }

    #[test]
    fn invalid_selections() {
        let catalog = catalog();
        assert_eq!(
            racial_ability_bonuses(&selection("orc", None, &[]), &catalog),
            Err(RaceError::UnknownRace("orc".to_string()))
        );
        assert_eq!(
            racial_ability_bonuses(&selection("elf", Some("hill-dwarf"), &[]), &catalog),
            Err(RaceError::SubraceNotOfRace {
                subrace: "hill-dwarf".to_string(),
                race: "elf".to_string()
            })
        );
        assert_eq!(
            racial_ability_bonuses(&selection("dwarf", None, &[Ability::Str]), &catalog),
            Err(RaceError::WrongNumberOfChoices {
                expected: 0,
                got: 1
            })
        );
    }

    #[test]
    fn final_scores_are_base_plus_bonuses() {
        let base = AbilityScores {
            str: 15,
            dex: 14,
            con: 13,
            int: 12,
            wis: 10,
            cha: 8,
        };
        let bonuses =
            racial_ability_bonuses(&selection("dwarf", Some("hill-dwarf"), &[]), &catalog())
                .unwrap();
        let total = add(&base, &bonuses);
        assert_eq!(total.con, 15);
        assert_eq!(total.wis, 11);
        assert_eq!(ability_modifier(&total, Ability::Con), 2);
    }
}
