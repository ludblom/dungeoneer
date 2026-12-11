use dungeoneer_types::character::ability::{Ability, AbilityBonus, AbilityScores};
use dungeoneer_types::character::defense::Defense;
use dungeoneer_types::character::race::{RaceSelection, Trait};
use dungeoneer_types::character::skill::{Skill, SkillFrom};

use crate::catalog::RaceCatalog;
use crate::character::class::skill_from_index;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaceError {
    UnknownRace(String),
    UnknownSubrace(String),
    SubraceNotOfRace { subrace: String, race: String },
    WrongNumberOfChoices { expected: usize, got: usize },
    InvalidChoice(Ability),
    DuplicateChoice(Ability),
}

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

pub fn race_name(selection: &RaceSelection, races: &RaceCatalog) -> String {
    if let Some(index) = &selection.subrace {
        return races
            .subrace(index)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| index.clone());
    }
    races
        .race(&selection.race)
        .map(|r| r.name.clone())
        .unwrap_or_else(|| selection.race.clone())
}

pub fn racial_traits<'a>(selection: &RaceSelection, races: &'a RaceCatalog) -> Vec<&'a Trait> {
    let race_traits = races
        .race(&selection.race)
        .map(|r| r.traits.as_slice())
        .unwrap_or_default();
    let subrace_traits = selection
        .subrace
        .as_ref()
        .and_then(|index| races.subrace(index))
        .map(|s| s.racial_traits.as_slice())
        .unwrap_or_default();

    race_traits
        .iter()
        .chain(subrace_traits)
        .filter_map(|r| races.race_trait(&r.index))
        .collect()
}

pub fn racial_skills(selection: &RaceSelection, races: &RaceCatalog) -> Vec<(Skill, SkillFrom)> {
    racial_traits(selection, races)
        .iter()
        .flat_map(|t| {
            t.proficiencies
                .iter()
                .filter_map(|p| skill_from_index(&p.index))
                .map(|skill| (skill, SkillFrom::Race(t.name.clone())))
        })
        .collect()
}

pub fn darkvision(selection: &RaceSelection, races: &RaceCatalog) -> Option<u32> {
    racial_traits(selection, races)
        .iter()
        .any(|t| t.index == "darkvision")
        .then_some(60)
}

pub fn racial_defenses(selection: &RaceSelection, races: &RaceCatalog) -> Vec<Defense> {
    // TODO: Dragonborn "damage-resistance" depends on the draconic ancestry, which
    // RaceSelection doesn't store yet.
    let mut defenses = Vec::new();
    for t in racial_traits(selection, races) {
        match t.index.as_str() {
            "dwarven-resilience" => {
                defenses.push(Defense::Resistance("poison".to_string()));
                defenses.push(Defense::SaveAdvantage("poison".to_string()));
            }
            "fey-ancestry" => {
                defenses.push(Defense::SaveAdvantage("being charmed".to_string()));
                defenses.push(Defense::Immunity("magical sleep".to_string()));
            }
            "brave" => defenses.push(Defense::SaveAdvantage("being frightened".to_string())),
            "gnome-cunning" => defenses.push(Defense::SaveAdvantage(
                "magic (INT, WIS and CHA saves)".to_string(),
            )),
            "hellish-resistance" => defenses.push(Defense::Resistance("fire".to_string())),
            _ => {}
        }
    }
    defenses
}

fn add_bonuses(scores: &mut AbilityScores, bonuses: &[AbilityBonus]) {
    for b in bonuses {
        *scores.get_mut(b.ability) += b.bonus;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::ability::{ability_modifier, add};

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

        assert_eq!(
            racial_ability_bonuses(&selection("half-elf", None, &[Ability::Str]), &catalog),
            Err(RaceError::WrongNumberOfChoices {
                expected: 2,
                got: 1
            })
        );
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

    #[test]
    fn race_names() {
        let races = catalog();
        assert_eq!(
            race_name(&selection("dwarf", Some("hill-dwarf"), &[]), &races),
            "Hill Dwarf"
        );
        assert_eq!(race_name(&selection("human", None, &[]), &races), "Human");
        assert_eq!(
            race_name(&selection("wookiee", None, &[]), &races),
            "wookiee"
        );
    }

    #[test]
    fn traits_include_subrace() {
        let races = catalog();
        let traits = racial_traits(&selection("dwarf", Some("hill-dwarf"), &[]), &races);
        let indexes: Vec<_> = traits.iter().map(|t| t.index.as_str()).collect();
        assert!(indexes.contains(&"darkvision"));
        assert!(indexes.contains(&"dwarven-toughness"));
        assert!(racial_traits(&selection("wookiee", None, &[]), &races).is_empty());
    }

    #[test]
    fn darkvision_range() {
        let races = catalog();
        assert_eq!(darkvision(&selection("dwarf", None, &[]), &races), Some(60));
        assert_eq!(darkvision(&selection("human", None, &[]), &races), None);
    }

    #[test]
    fn dwarf_and_elf_defenses() {
        let races = catalog();
        assert_eq!(
            racial_defenses(&selection("dwarf", Some("hill-dwarf"), &[]), &races),
            [
                Defense::Resistance("poison".to_string()),
                Defense::SaveAdvantage("poison".to_string()),
            ]
        );
        assert_eq!(
            racial_defenses(&selection("elf", Some("high-elf"), &[]), &races),
            [
                Defense::SaveAdvantage("being charmed".to_string()),
                Defense::Immunity("magical sleep".to_string()),
            ]
        );
        assert!(racial_defenses(&selection("human", None, &[]), &races).is_empty());
    }
}
