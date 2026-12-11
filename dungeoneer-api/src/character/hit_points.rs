use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::class::ClassSelection;
use std::fmt;

use dungeoneer_types::character::hit_points::{
    DeathSaveOutcome, DeathSaves, DeathState, HitPoints,
};
use dungeoneer_types::character::Character;

use crate::catalog::{ClassCatalog, RaceCatalog};
use crate::character::ability::ability_modifier;
use crate::character::class::{class_selections, selected_class, selected_subclass, ClassError};
use crate::character::race::racial_traits;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathSaveError {
    NotDying,
    Stable,
    Dead,
    InvalidRoll(i64),
}

impl fmt::Display for DeathSaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeathSaveError::NotDying => write!(f, "you are not at 0 HP"),
            DeathSaveError::Stable => write!(f, "you are stable, no more death saves needed"),
            DeathSaveError::Dead => write!(f, "you are dead"),
            DeathSaveError::InvalidRoll(roll) => write!(f, "{roll} is not a d20 roll (1-20)"),
        }
    }
}

impl std::error::Error for DeathSaveError {}

pub fn max_hit_points(
    character: &Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Result<i64, ClassError> {
    let con = ability_modifier(scores, Ability::Con);
    let mut total = 0;
    let mut levels = 0;
    for (i, selection) in class_selections(character)?.iter().enumerate() {
        let starting = i == 0;
        let die = selected_class(selection, classes)?.hit_die;
        let level = if starting {
            selection.level.max(1)
        } else {
            selection.level
        };
        let rolls = &selection.hit_point_rolls;

        let allowed = (if starting { level - 1 } else { level }) as usize;
        if rolls.len() > allowed {
            return Err(ClassError::TooManyHitPointRolls {
                allowed,
                got: rolls.len(),
            });
        }
        if let Some(&roll) = rolls.iter().find(|&&roll| roll == 0 || roll > die) {
            return Err(ClassError::InvalidHitPointRoll { roll, die });
        }

        let average = die / 2 + 1;
        let rolled = (0..allowed).map(|i| rolls.get(i).copied().unwrap_or(average));
        let first = starting.then_some(die);
        total += first
            .into_iter()
            .chain(rolled)
            .map(|hp| (i64::from(hp) + con).max(1))
            .sum::<i64>();
        total += class_bonus_per_level(selection, classes) * i64::from(level);
        levels += level;
    }
    Ok(total + racial_bonus_per_level(character, races) * i64::from(levels))
}

fn racial_bonus_per_level(character: &Character, races: &RaceCatalog) -> i64 {
    let traits = racial_traits(&character.race, races);
    i64::from(traits.iter().any(|t| t.index == "dwarven-toughness"))
}

fn class_bonus_per_level(selection: &ClassSelection, classes: &ClassCatalog) -> i64 {
    match selected_subclass(selection, classes) {
        Ok(Some(subclass)) if subclass.index == "draconic" => 1,
        _ => 0,
    }
}

pub fn current_hit_points(hit_points: &HitPoints, max: i64) -> i64 {
    (max - i64::from(hit_points.damage_taken)).max(0)
}

pub fn take_damage(hit_points: &mut HitPoints, amount: u32, max: i64) {
    let absorbed = amount.min(hit_points.temporary);
    hit_points.temporary -= absorbed;
    let damage = amount - absorbed;
    let max = u32::try_from(max).unwrap_or(0);
    let current = max.saturating_sub(hit_points.damage_taken);
    let saves = &mut hit_points.death_saves;
    if damage >= current + max {
        saves.failures = 3;
    } else if current == 0 && damage > 0 && saves.failures < 3 {
        if saves.successes >= 3 {
            *saves = DeathSaves::default();
        }
        saves.failures += 1;
    }
    hit_points.damage_taken = hit_points.damage_taken.saturating_add(damage).min(max);
}

pub fn heal(hit_points: &mut HitPoints, amount: u32, max: i64) {
    let max = u32::try_from(max).unwrap_or(0);
    hit_points.damage_taken = hit_points.damage_taken.min(max).saturating_sub(amount);
    if amount > 0 {
        hit_points.death_saves = DeathSaves::default();
    }
}

pub fn death_state(hit_points: &HitPoints, max: i64) -> Option<DeathState> {
    let saves = hit_points.death_saves;
    if saves.failures >= 3 {
        Some(DeathState::Dead)
    } else if current_hit_points(hit_points, max) > 0 {
        None
    } else if saves.successes >= 3 {
        Some(DeathState::Stable)
    } else {
        Some(DeathState::Dying(saves))
    }
}

pub fn death_save(
    hit_points: &mut HitPoints,
    roll: i64,
    max: i64,
) -> Result<DeathSaveOutcome, DeathSaveError> {
    if !(1..=20).contains(&roll) {
        return Err(DeathSaveError::InvalidRoll(roll));
    }
    let saves = match death_state(hit_points, max) {
        None => return Err(DeathSaveError::NotDying),
        Some(DeathState::Stable) => return Err(DeathSaveError::Stable),
        Some(DeathState::Dead) => return Err(DeathSaveError::Dead),
        Some(DeathState::Dying(_)) => &mut hit_points.death_saves,
    };
    Ok(match roll {
        20 => {
            heal(hit_points, 1, max);
            DeathSaveOutcome::BackOnYourFeet
        }
        1 => {
            saves.failures = (saves.failures + 2).min(3);
            DeathSaveOutcome::TwoFailures
        }
        10.. => {
            saves.successes += 1;
            DeathSaveOutcome::Success
        }
        _ => {
            saves.failures += 1;
            DeathSaveOutcome::Failure
        }
    })
}

pub fn gain_temporary(hit_points: &mut HitPoints, amount: u32) {
    hit_points.temporary = hit_points.temporary.max(amount);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use dungeoneer_types::character::class::ClassSelection;
    use dungeoneer_types::character::race::RaceSelection;

    fn character(race: &str, subrace: Option<&str>, class: &str, level: u32) -> Character {
        let mut character = Character {
            race: RaceSelection {
                race: race.to_string(),
                subrace: subrace.map(str::to_string),
                ..Default::default()
            },
            classes: vec![ClassSelection {
                class: class.to_string(),
                level,
                ..Default::default()
            }],
            ..Default::default()
        };
        character.base_scores = AbilityScores {
            str: 10,
            dex: 10,
            con: 14,
            int: 10,
            wis: 10,
            cha: 10,
        };
        character
    }

    fn max(character: &Character) -> Result<i64, ClassError> {
        let catalog = Catalog::load().unwrap();
        max_hit_points(
            character,
            &catalog.races,
            &catalog.classes,
            &character.base_scores,
        )
    }

    #[test]
    fn full_die_then_average() {
        assert_eq!(max(&character("human", None, "fighter", 1)), Ok(10 + 2));
        assert_eq!(
            max(&character("human", None, "fighter", 3)),
            Ok(12 + 2 * (6 + 2))
        );
        assert_eq!(
            max(&character("human", None, "wizard", 2)),
            Ok(6 + 2 + 4 + 2)
        );
    }

    #[test]
    fn rolls_replace_the_average() {
        let mut fighter = character("human", None, "fighter", 4);
        fighter.classes[0].hit_point_rolls = vec![10, 1];
        assert_eq!(max(&fighter), Ok(12 + 12 + 3 + 8));
        fighter.classes[0].hit_point_rolls = vec![10, 1, 5, 5];
        assert_eq!(
            max(&fighter),
            Err(ClassError::TooManyHitPointRolls { allowed: 3, got: 4 })
        );
        fighter.classes[0].hit_point_rolls = vec![11];
        assert_eq!(
            max(&fighter),
            Err(ClassError::InvalidHitPointRoll { roll: 11, die: 10 })
        );
    }

    #[test]
    fn at_least_one_per_level() {
        let mut wizard = character("human", None, "wizard", 3);
        wizard.base_scores.con = 1;
        wizard.classes[0].hit_point_rolls = vec![1, 1];
        assert_eq!(max(&wizard), Ok(1 + 1 + 1));
    }

    #[test]
    fn hill_dwarf_and_draconic_add_one_per_level() {
        assert_eq!(
            max(&character("dwarf", Some("hill-dwarf"), "fighter", 2)),
            Ok(12 + 8 + 2)
        );
        let mut sorcerer = character("elf", Some("high-elf"), "sorcerer", 13);
        sorcerer.base_scores.con = 17;
        sorcerer.classes[0].subclass = Some("draconic".to_string());
        assert_eq!(max(&sorcerer), Ok(106));
    }

    fn add_class<'a>(
        character: &'a mut Character,
        class: &str,
        level: u32,
    ) -> &'a mut ClassSelection {
        character.classes.push(ClassSelection {
            class: class.to_string(),
            level,
            ..Default::default()
        });
        character.classes.last_mut().unwrap()
    }

    #[test]
    fn only_the_starting_class_gets_the_full_die() {
        let mut fighter = character("human", None, "fighter", 1);
        add_class(&mut fighter, "wizard", 2);
        assert_eq!(max(&fighter), Ok(10 + 2 + 2 * (4 + 2)));

        let mut wizard = character("human", None, "wizard", 2);
        add_class(&mut wizard, "fighter", 1);
        assert_eq!(max(&wizard), Ok(6 + 2 + (4 + 2) + (6 + 2)));
    }

    #[test]
    fn every_level_of_a_later_class_can_be_rolled() {
        let mut fighter = character("human", None, "fighter", 1);
        add_class(&mut fighter, "wizard", 2).hit_point_rolls = vec![6, 1];
        assert_eq!(max(&fighter), Ok(12 + 8 + 3));
        fighter.classes[1].hit_point_rolls = vec![6, 1, 1];
        assert_eq!(
            max(&fighter),
            Err(ClassError::TooManyHitPointRolls { allowed: 2, got: 3 })
        );
    }

    #[test]
    fn draconic_counts_sorcerer_levels_and_dwarves_count_all() {
        let mut fighter = character("dwarf", Some("hill-dwarf"), "fighter", 1);
        add_class(&mut fighter, "sorcerer", 2).subclass = Some("draconic".to_string());
        let dice = 12 + 2 * (4 + 2);
        assert_eq!(max(&fighter), Ok(dice + 2 + 3));
    }

    #[test]
    fn needs_a_class() {
        let mut nobody = character("human", None, "fighter", 1);
        nobody.classes.clear();
        assert_eq!(max(&nobody), Err(ClassError::NoClass));
    }

    #[test]
    fn unknown_class() {
        assert_eq!(
            max(&character("human", None, "blood-hunter", 1)),
            Err(ClassError::UnknownClass("blood-hunter".to_string()))
        );
    }

    #[test]
    fn temporary_hit_points_absorb_damage_first() {
        let mut hp = HitPoints::default();
        gain_temporary(&mut hp, 5);
        gain_temporary(&mut hp, 3);
        assert_eq!(hp.temporary, 5);
        take_damage(&mut hp, 8, 20);
        assert_eq!(
            hp,
            HitPoints {
                damage_taken: 3,
                temporary: 0,
                ..Default::default()
            }
        );
        assert_eq!(current_hit_points(&hp, 20), 17);
    }

    #[test]
    fn damage_and_healing_stay_within_zero_and_max() {
        let mut hp = HitPoints::default();
        take_damage(&mut hp, 50, 20);
        assert_eq!(current_hit_points(&hp, 20), 0);
        heal(&mut hp, 5, 20);
        assert_eq!(current_hit_points(&hp, 20), 5);
        heal(&mut hp, 100, 20);
        assert_eq!(hp.damage_taken, 0);
        hp.damage_taken = 30;
        heal(&mut hp, 4, 20);
        assert_eq!(current_hit_points(&hp, 20), 4);
    }

    fn dying() -> HitPoints {
        let mut hp = HitPoints::default();
        take_damage(&mut hp, 20, 20);
        hp
    }

    fn saves(successes: u8, failures: u8) -> Option<DeathState> {
        Some(DeathState::Dying(DeathSaves {
            successes,
            failures,
        }))
    }

    #[test]
    fn death_saves_only_at_zero_hit_points() {
        let mut hp = HitPoints::default();
        assert_eq!(death_state(&hp, 20), None);
        assert_eq!(death_save(&mut hp, 15, 20), Err(DeathSaveError::NotDying));
        let mut hp = dying();
        assert_eq!(death_state(&hp, 20), saves(0, 0));
        assert_eq!(
            death_save(&mut hp, 21, 20),
            Err(DeathSaveError::InvalidRoll(21))
        );
    }

    #[test]
    fn three_successes_make_you_stable() {
        let mut hp = dying();
        assert_eq!(death_save(&mut hp, 10, 20), Ok(DeathSaveOutcome::Success));
        assert_eq!(death_save(&mut hp, 9, 20), Ok(DeathSaveOutcome::Failure));
        assert_eq!(death_state(&hp, 20), saves(1, 1));
        death_save(&mut hp, 14, 20).unwrap();
        death_save(&mut hp, 19, 20).unwrap();
        assert_eq!(death_state(&hp, 20), Some(DeathState::Stable));
        assert_eq!(death_save(&mut hp, 15, 20), Err(DeathSaveError::Stable));
    }

    #[test]
    fn three_failures_and_you_are_dead() {
        let mut hp = dying();
        death_save(&mut hp, 5, 20).unwrap();
        assert_eq!(
            death_save(&mut hp, 1, 20),
            Ok(DeathSaveOutcome::TwoFailures)
        );
        assert_eq!(death_state(&hp, 20), Some(DeathState::Dead));
        assert_eq!(death_save(&mut hp, 15, 20), Err(DeathSaveError::Dead));
    }

    #[test]
    fn a_natural_twenty_gets_you_back_up() {
        let mut hp = dying();
        death_save(&mut hp, 3, 20).unwrap();
        assert_eq!(
            death_save(&mut hp, 20, 20),
            Ok(DeathSaveOutcome::BackOnYourFeet)
        );
        assert_eq!(current_hit_points(&hp, 20), 1);
        assert_eq!(hp.death_saves, DeathSaves::default());
    }

    #[test]
    fn damage_at_zero_is_a_failure() {
        let mut hp = dying();
        take_damage(&mut hp, 3, 20);
        assert_eq!(death_state(&hp, 20), saves(0, 1));
        for roll in [10, 10, 10] {
            death_save(&mut hp, roll, 20).unwrap();
        }
        take_damage(&mut hp, 3, 20);
        assert_eq!(death_state(&hp, 20), saves(0, 1));
    }

    #[test]
    fn massive_damage_kills_outright() {
        let mut hp = HitPoints::default();
        take_damage(&mut hp, 39, 20);
        assert_eq!(death_state(&hp, 20), saves(0, 0));
        let mut hp = HitPoints::default();
        take_damage(&mut hp, 40, 20);
        assert_eq!(death_state(&hp, 20), Some(DeathState::Dead));
        let mut hp = dying();
        take_damage(&mut hp, 20, 20);
        assert_eq!(death_state(&hp, 20), Some(DeathState::Dead));
    }

    #[test]
    fn healing_clears_death_saves() {
        let mut hp = dying();
        death_save(&mut hp, 2, 20).unwrap();
        death_save(&mut hp, 2, 20).unwrap();
        heal(&mut hp, 3, 20);
        assert_eq!(death_state(&hp, 20), None);
        assert_eq!(hp.death_saves, DeathSaves::default());
    }
}
