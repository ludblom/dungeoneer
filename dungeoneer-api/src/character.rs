use dungeoneer_types::ability::{Ability, AbilityScores};
use dungeoneer_types::armor::ArmorCategory;
use dungeoneer_types::character::Character;

use crate::abilities::{ability_modifier, add};
use crate::armor;
use crate::catalog::{ItemCatalog, RaceCatalog};
use crate::inventory::equipped_armor;
use crate::race::{racial_ability_bonuses, RaceError};

pub fn ability_scores(
    character: &Character,
    races: &RaceCatalog,
) -> Result<AbilityScores, RaceError> {
    let bonuses = racial_ability_bonuses(&character.race, races)?;
    Ok(add(&character.base_scores, &bonuses))
}

pub fn armor_class(character: &Character, items: &ItemCatalog, scores: &AbilityScores) -> i64 {
    let (body, shield) = equipped_armor(&character.inventory, items);
    armor::armor_class(body, shield, ability_modifier(scores, Ability::Dex))
}

/// +2 at levels 1–4, +3 at 5–8, +4 at 9–12, +5 at 13–16, +6 at 17–20.
/// Levels outside 1–20 are treated as the nearest valid level.
pub fn proficiency_bonus(level: u32) -> i64 {
    2 + (i64::from(level.clamp(1, 20)) - 1) / 4
}

/// The ability modifier, plus the proficiency bonus if proficient in the save.
pub fn saving_throw(character: &Character, scores: &AbilityScores, ability: Ability) -> i64 {
    let bonus = if character.proficiencies.saving_throws.contains(&ability) {
        proficiency_bonus(character.level)
    } else {
        0
    };
    ability_modifier(scores, ability) + bonus
}

pub fn initiative(scores: &AbilityScores) -> i64 {
    ability_modifier(scores, Ability::Dex)
}

pub fn walking_speed(
    character: &Character,
    races: &RaceCatalog,
    items: &ItemCatalog,
    scores: &AbilityScores,
) -> Option<u32> {
    let race = races.race(&character.race.race)?;
    let (body, _) = equipped_armor(&character.inventory, items);
    let too_heavy = body.is_some_and(|a| {
        a.armor_category == ArmorCategory::Heavy && scores.str < i64::from(a.str_minimum)
    });

    if too_heavy && race.index != "dwarf" {
        Some(race.speed.saturating_sub(10))
    } else {
        Some(race.speed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::inventory::{add_item, set_equipped};
    use dungeoneer_types::race::RaceSelection;

    fn character(race: &str, subrace: Option<&str>, str: i64) -> Character {
        let mut character = Character {
            race: RaceSelection {
                race: race.to_string(),
                subrace: subrace.map(str::to_string),
                ..Default::default()
            },
            ..Default::default()
        };
        character.base_scores = AbilityScores {
            str,
            dex: 13,
            con: 14,
            int: 8,
            wis: 12,
            cha: 10,
        };
        character
    }

    fn wear(character: &mut Character, items: &ItemCatalog, index: &str) {
        add_item(&mut character.inventory, items, index, 1).unwrap();
        set_equipped(&mut character.inventory, items, index, true).unwrap();
    }

    #[test]
    fn hill_dwarf_scores() {
        let catalog = Catalog::load().unwrap();
        let scores =
            ability_scores(&character("dwarf", Some("hill-dwarf"), 15), &catalog.races).unwrap();
        assert_eq!(scores.con, 16);
        assert_eq!(scores.wis, 13);
        assert_eq!(scores.str, 15);
    }

    #[test]
    fn armor_class_with_and_without_armor() {
        let catalog = Catalog::load().unwrap();
        let mut thorin = character("dwarf", None, 15);
        let scores = thorin.base_scores; // DEX 13: +1
        assert_eq!(armor_class(&thorin, &catalog.items, &scores), 11);

        wear(&mut thorin, &catalog.items, "chain-mail");
        wear(&mut thorin, &catalog.items, "shield");
        assert_eq!(armor_class(&thorin, &catalog.items, &scores), 18);
    }

    #[test]
    fn proficiency_bonus_by_level() {
        let bonuses: Vec<_> = [0, 1, 4, 5, 8, 9, 12, 13, 16, 17, 20, 25]
            .map(proficiency_bonus)
            .to_vec();
        assert_eq!(bonuses, [2, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 6]);
    }

    #[test]
    fn saving_throws_add_proficiency() {
        let mut fighter = character("human", None, 15);
        fighter.level = 5;
        fighter.proficiencies.saving_throws = vec![Ability::Str, Ability::Con];
        let scores = fighter.base_scores;
        assert_eq!(saving_throw(&fighter, &scores, Ability::Str), 2 + 3);
        assert_eq!(saving_throw(&fighter, &scores, Ability::Dex), 1);
    }

    #[test]
    fn initiative_is_dex() {
        let scores = character("human", None, 10).base_scores;
        assert_eq!(initiative(&scores), 1);
    }

    #[test]
    fn heavy_armor_slows_the_weak_but_not_dwarves() {
        let catalog = Catalog::load().unwrap();
        let items = &catalog.items;

        // Chain mail needs STR 13.
        let mut weak_human = character("human", None, 10);
        let scores = weak_human.base_scores;
        assert_eq!(
            walking_speed(&weak_human, &catalog.races, items, &scores),
            Some(30)
        );
        wear(&mut weak_human, items, "chain-mail");
        assert_eq!(
            walking_speed(&weak_human, &catalog.races, items, &scores),
            Some(20)
        );

        let mut strong_human = character("human", None, 15);
        let scores = strong_human.base_scores;
        wear(&mut strong_human, items, "chain-mail");
        assert_eq!(
            walking_speed(&strong_human, &catalog.races, items, &scores),
            Some(30)
        );

        let mut weak_dwarf = character("dwarf", None, 10);
        let scores = weak_dwarf.base_scores;
        wear(&mut weak_dwarf, items, "chain-mail");
        assert_eq!(
            walking_speed(&weak_dwarf, &catalog.races, items, &scores),
            Some(25)
        );
    }

    #[test]
    fn unknown_race_has_no_speed() {
        let catalog = Catalog::load().unwrap();
        let wookiee = character("wookiee", None, 10);
        let scores = wookiee.base_scores;
        assert_eq!(
            walking_speed(&wookiee, &catalog.races, &catalog.items, &scores),
            None
        );
    }
}
