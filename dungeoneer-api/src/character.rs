pub mod ability;
pub mod class;
pub mod hit_points;
pub mod inventory;
pub mod race;
pub mod skill;

use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::skill::Skill;
use dungeoneer_types::character::Character;
use dungeoneer_types::equipment::armor::ArmorCategory;

use crate::catalog::{ClassCatalog, ItemCatalog, RaceCatalog};
use crate::character::ability::{ability_modifier, add};
use crate::character::class::{
    class_improvements, class_skills, selected_class, unarmored_defenses, ClassError,
};
use crate::character::inventory::equipped_armor;
use crate::character::race::{racial_ability_bonuses, RaceError};
use crate::equipment::armor;
use crate::equipment::magic_items::{item_bonuses, item_unarmored_defenses};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proficiencies {
    pub saving_throws: Vec<Ability>,
    pub skills: Vec<Skill>,
}

pub fn proficiencies(
    character: &Character,
    classes: &ClassCatalog,
) -> Result<Proficiencies, ClassError> {
    let class = selected_class(&character.class, classes)?;
    Ok(Proficiencies {
        saving_throws: class.saving_throws.clone(),
        skills: class_skills(&character.class, classes)?,
    })
}

pub fn character_level(character: &Character) -> u32 {
    character.class.level
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoreError {
    Race(RaceError),
    Class(ClassError),
    AboveMaximum(Ability),
}

pub const MAX_IMPROVED_SCORE: i64 = 20;

pub fn ability_scores(
    character: &Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
) -> Result<AbilityScores, ScoreError> {
    let bonuses = racial_ability_bonuses(&character.race, races).map_err(ScoreError::Race)?;
    let mut scores = add(&character.base_scores, &bonuses);
    let improvements = class_improvements(&character.class, classes).map_err(ScoreError::Class)?;
    for &ability in improvements.iter().flatten() {
        let score = scores.get_mut(ability);
        if *score >= MAX_IMPROVED_SCORE {
            return Err(ScoreError::AboveMaximum(ability));
        }
        *score += 1;
    }
    Ok(scores)
}

pub fn armor_class(
    character: &Character,
    items: &ItemCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> i64 {
    let (body, shield) = equipped_armor(&character.inventory, items);
    let mut ac = armor::armor_class(body, shield, ability_modifier(scores, Ability::Dex));
    if body.is_none() {
        let mut defenses = unarmored_defenses(&character.class, classes);
        defenses.extend(item_unarmored_defenses(&character.inventory, items));
        ac = defenses
            .iter()
            .filter_map(|defense| armor::unarmored_armor_class(defense, shield, scores))
            .fold(ac, i64::max);
    }
    ac + item_bonuses(&character.inventory, items).armor_class
}

pub fn proficiency_bonus(level: u32) -> i64 {
    2 + (i64::from(level.clamp(1, 20)) - 1) / 4
}

pub fn saving_throw(
    character: &Character,
    items: &ItemCatalog,
    proficiencies: &Proficiencies,
    scores: &AbilityScores,
    ability: Ability,
) -> i64 {
    let proficiency = if proficiencies.saving_throws.contains(&ability) {
        proficiency_bonus(character_level(character))
    } else {
        0
    };
    let items_bonus = item_bonuses(&character.inventory, items).saving_throws;
    ability_modifier(scores, ability) + proficiency + items_bonus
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
    use crate::character::inventory::{add_item, set_attuned, set_equipped};
    use dungeoneer_types::character::class::ClassSelection;
    use dungeoneer_types::character::race::RaceSelection;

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
        let scores = ability_scores(
            &character("dwarf", Some("hill-dwarf"), 15),
            &catalog.races,
            &catalog.classes,
        )
        .unwrap();
        assert_eq!(scores.con, 16);
        assert_eq!(scores.wis, 13);
        assert_eq!(scores.str, 15);
    }

    #[test]
    fn improvements_add_to_the_scores() {
        let catalog = Catalog::load().unwrap();
        let mut thorin = character("dwarf", Some("hill-dwarf"), 15);
        thorin.class.class = "fighter".to_string();
        thorin.class.level = 6;
        thorin.class.ability_score_improvements =
            vec![[Ability::Str, Ability::Str], [Ability::Con, Ability::Dex]];
        let scores = ability_scores(&thorin, &catalog.races, &catalog.classes).unwrap();
        assert_eq!(scores.str, 17);
        assert_eq!(scores.con, 17);
        assert_eq!(scores.dex, 14);
    }

    #[test]
    fn improvements_stop_at_twenty() {
        let catalog = Catalog::load().unwrap();
        let mut thorin = character("dwarf", Some("hill-dwarf"), 19);
        thorin.class.class = "fighter".to_string();
        thorin.class.level = 4;
        thorin.class.ability_score_improvements = vec![[Ability::Str, Ability::Str]];
        assert_eq!(
            ability_scores(&thorin, &catalog.races, &catalog.classes),
            Err(ScoreError::AboveMaximum(Ability::Str))
        );
    }

    #[test]
    fn too_many_improvements_for_the_level() {
        let catalog = Catalog::load().unwrap();
        let mut thorin = character("dwarf", Some("hill-dwarf"), 15);
        thorin.class.class = "fighter".to_string();
        thorin.class.level = 3;
        thorin.class.ability_score_improvements = vec![[Ability::Str, Ability::Str]];
        assert_eq!(
            ability_scores(&thorin, &catalog.races, &catalog.classes),
            Err(ScoreError::Class(ClassError::TooManyImprovements {
                allowed: 0,
                got: 1
            }))
        );
    }

    #[test]
    fn armor_class_with_and_without_armor() {
        let catalog = Catalog::load().unwrap();
        let mut thorin = character("dwarf", None, 15);
        let scores = thorin.base_scores; // DEX 13: +1
        assert_eq!(
            armor_class(&thorin, &catalog.items, &catalog.classes, &scores),
            11
        );

        wear(&mut thorin, &catalog.items, "chain-mail");
        wear(&mut thorin, &catalog.items, "shield");
        assert_eq!(
            armor_class(&thorin, &catalog.items, &catalog.classes, &scores),
            18
        );
    }

    #[test]
    fn attuned_items_add_to_ac_and_saves() {
        let catalog = Catalog::load().unwrap();
        let mut sorcerer = character("human", None, 10);
        sorcerer.class.class = "sorcerer".to_string();
        sorcerer.class.subclass = Some("draconic".to_string());
        sorcerer.class.level = 1;
        let scores = sorcerer.base_scores;
        let proficiencies = Proficiencies::default();
        let ac = |c: &Character| armor_class(c, &catalog.items, &catalog.classes, &scores);
        let save =
            |c: &Character| saving_throw(c, &catalog.items, &proficiencies, &scores, Ability::Wis);

        for index in ["bracers-of-defense", "cloak-of-protection"] {
            wear(&mut sorcerer, &catalog.items, index);
        }
        assert_eq!(ac(&sorcerer), 13 + 1);
        assert_eq!(save(&sorcerer), 1);

        for index in ["bracers-of-defense", "cloak-of-protection"] {
            set_attuned(&mut sorcerer.inventory, &catalog.items, index, true).unwrap();
        }
        assert_eq!(ac(&sorcerer), 13 + 1 + 2 + 1);
        assert_eq!(save(&sorcerer), 1 + 1);
    }

    #[test]
    fn robe_of_the_archmagi_is_unarmored_defense() {
        let catalog = Catalog::load().unwrap();
        let mut wizard = character("human", None, 10);
        wizard.class.class = "wizard".to_string();
        wizard.class.level = 1;
        wear(&mut wizard, &catalog.items, "robe-of-the-archmagi");
        set_attuned(
            &mut wizard.inventory,
            &catalog.items,
            "robe-of-the-archmagi",
            true,
        )
        .unwrap();
        let ac = armor_class(
            &wizard,
            &catalog.items,
            &catalog.classes,
            &wizard.base_scores,
        );
        assert_eq!(ac, 15 + 1);
    }

    #[test]
    fn unarmored_defense_only_without_body_armor() {
        let catalog = Catalog::load().unwrap();
        let ac = |c: &Character| armor_class(c, &catalog.items, &catalog.classes, &c.base_scores);

        let mut sorcerer = character("human", None, 10);
        sorcerer.class.class = "sorcerer".to_string();
        sorcerer.class.level = 1;
        assert_eq!(ac(&sorcerer), 11);
        sorcerer.class.subclass = Some("draconic".to_string());
        assert_eq!(ac(&sorcerer), 13 + 1);
        wear(&mut sorcerer, &catalog.items, "shield");
        assert_eq!(ac(&sorcerer), 13 + 1 + 2);
        wear(&mut sorcerer, &catalog.items, "chain-mail");
        assert_eq!(ac(&sorcerer), 16 + 2);

        let mut monk = character("human", None, 10);
        monk.class.class = "monk".to_string();
        assert_eq!(ac(&monk), 10 + 1 + 1);
        wear(&mut monk, &catalog.items, "shield");
        assert_eq!(ac(&monk), 10 + 1 + 2);

        let mut barbarian = character("human", None, 10);
        barbarian.class.class = "barbarian".to_string();
        wear(&mut barbarian, &catalog.items, "shield");
        assert_eq!(ac(&barbarian), 10 + 1 + 2 + 2);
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
        let catalog = Catalog::load().unwrap();
        let mut fighter = character("human", None, 15);
        fighter.class.level = 5;
        let proficiencies = Proficiencies {
            saving_throws: vec![Ability::Str, Ability::Con],
            ..Default::default()
        };
        let scores = fighter.base_scores;
        assert_eq!(
            saving_throw(
                &fighter,
                &catalog.items,
                &proficiencies,
                &scores,
                Ability::Str
            ),
            2 + 3
        );
        assert_eq!(
            saving_throw(
                &fighter,
                &catalog.items,
                &proficiencies,
                &scores,
                Ability::Dex
            ),
            1
        );
    }

    #[test]
    fn proficiencies_come_from_the_class() {
        let catalog = Catalog::load().unwrap();
        let mut fighter = character("human", None, 15);
        fighter.class = ClassSelection {
            class: "fighter".to_string(),
            subclass: None,
            level: 1,
            skill_choices: vec![Skill::Athletics, Skill::Perception],
            ability_score_improvements: Vec::new(),
            hit_point_rolls: Vec::new(),
        };
        let proficiencies = proficiencies(&fighter, &catalog.classes).unwrap();
        assert_eq!(proficiencies.saving_throws, [Ability::Str, Ability::Con]);
        assert_eq!(proficiencies.skills, [Skill::Athletics, Skill::Perception]);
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
