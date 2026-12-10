use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::hit_points::HitPoints;
use dungeoneer_types::character::Character;

use crate::catalog::{ClassCatalog, RaceCatalog};
use crate::character::ability::ability_modifier;
use crate::character::class::{selected_class, selected_subclass, ClassError};
use crate::character::race::racial_traits;

pub fn max_hit_points(
    character: &Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Result<i64, ClassError> {
    let selection = &character.class;
    let die = selected_class(selection, classes)?.hit_die;
    let level = selection.level.max(1);
    let rolls = &selection.hit_point_rolls;

    let allowed = (level - 1) as usize;
    if rolls.len() > allowed {
        return Err(ClassError::TooManyHitPointRolls {
            allowed,
            got: rolls.len(),
        });
    }
    if let Some(&roll) = rolls.iter().find(|&&roll| roll == 0 || roll > die) {
        return Err(ClassError::InvalidHitPointRoll { roll, die });
    }

    let con = ability_modifier(scores, Ability::Con);
    let average = die / 2 + 1;
    let later_levels = (0..allowed).map(|i| rolls.get(i).copied().unwrap_or(average));
    let from_dice: i64 = std::iter::once(die)
        .chain(later_levels)
        .map(|hp| (i64::from(hp) + con).max(1))
        .sum();
    Ok(from_dice + bonus_per_level(character, races, classes) * i64::from(level))
}

fn bonus_per_level(character: &Character, races: &RaceCatalog, classes: &ClassCatalog) -> i64 {
    let mut bonus = 0;
    let traits = racial_traits(&character.race, races);
    if traits.iter().any(|t| t.index == "dwarven-toughness") {
        bonus += 1;
    }
    if let Ok(Some(subclass)) = selected_subclass(&character.class, classes) {
        if subclass.index == "draconic" {
            bonus += 1;
        }
    }
    bonus
}

pub fn current_hit_points(hit_points: &HitPoints, max: i64) -> i64 {
    (max - i64::from(hit_points.damage_taken)).max(0)
}

pub fn take_damage(hit_points: &mut HitPoints, amount: u32, max: i64) {
    let absorbed = amount.min(hit_points.temporary);
    hit_points.temporary -= absorbed;
    let max = u32::try_from(max).unwrap_or(0);
    hit_points.damage_taken = hit_points
        .damage_taken
        .saturating_add(amount - absorbed)
        .min(max);
}

pub fn heal(hit_points: &mut HitPoints, amount: u32, max: i64) {
    let max = u32::try_from(max).unwrap_or(0);
    hit_points.damage_taken = hit_points.damage_taken.min(max).saturating_sub(amount);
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
            class: ClassSelection {
                class: class.to_string(),
                level,
                ..Default::default()
            },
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
        fighter.class.hit_point_rolls = vec![10, 1];
        assert_eq!(max(&fighter), Ok(12 + 12 + 3 + 8));
        fighter.class.hit_point_rolls = vec![10, 1, 5, 5];
        assert_eq!(
            max(&fighter),
            Err(ClassError::TooManyHitPointRolls { allowed: 3, got: 4 })
        );
        fighter.class.hit_point_rolls = vec![11];
        assert_eq!(
            max(&fighter),
            Err(ClassError::InvalidHitPointRoll { roll: 11, die: 10 })
        );
    }

    #[test]
    fn at_least_one_per_level() {
        let mut wizard = character("human", None, "wizard", 3);
        wizard.base_scores.con = 1;
        wizard.class.hit_point_rolls = vec![1, 1];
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
        sorcerer.class.subclass = Some("draconic".to_string());
        assert_eq!(max(&sorcerer), Ok(106));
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
                temporary: 0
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
}
