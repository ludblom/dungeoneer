pub mod ability;
pub mod attack;
pub mod background;
pub mod class;
pub mod hit_points;
pub mod inventory;
pub mod money;
pub mod race;
pub mod resources;
pub mod rest;
pub mod skill;
pub mod spell_grants;
pub mod spellcasting;
pub mod spells;

use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::skill::{Skill, SkillFrom};
use dungeoneer_types::character::Character;
use dungeoneer_types::character::Proficiencies;
use dungeoneer_types::equipment::armor::ArmorCategory;

use crate::catalog::{BackgroundCatalog, ClassCatalog, ItemCatalog, RaceCatalog};
use crate::character::ability::{ability_modifier, add};
use crate::character::background::{background_name, background_skills, BackgroundError};
use crate::character::class::{
    class_improvements, class_name, class_selections, class_skills, selected_class, starting_class,
    unarmored_defenses, ClassError,
};
use crate::character::inventory::equipped_armor;
use crate::character::race::{racial_ability_bonuses, racial_skills, RaceError};
use crate::equipment::armor;
use crate::equipment::magic_items::{item_bonuses, item_unarmored_defenses};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProficiencyError {
    Background(BackgroundError),
    Class(ClassError),
    DuplicateSkill(Skill),
}

pub fn skill_sources(
    character: &Character,
    races: &RaceCatalog,
    backgrounds: &BackgroundCatalog,
    classes: &ClassCatalog,
) -> Result<Vec<(Skill, SkillFrom)>, ProficiencyError> {
    let mut found = racial_skills(&character.race, races);
    if let Some(background) = &character.background {
        let from = SkillFrom::Background(background_name(background, backgrounds));
        let skills =
            background_skills(background, backgrounds).map_err(ProficiencyError::Background)?;
        found.extend(skills.into_iter().map(|skill| (skill, from.clone())));
    }
    let selections = class_selections(character).map_err(ProficiencyError::Class)?;
    for (i, selection) in selections.iter().enumerate() {
        let from = SkillFrom::Class(class_name(selection, classes));
        let chosen = class_skills(selection, classes, i == 0).map_err(ProficiencyError::Class)?;
        found.extend(chosen.into_iter().map(|skill| (skill, from.clone())));
    }
    for (i, (skill, _)) in found.iter().enumerate() {
        if found[..i].iter().any(|(earlier, _)| earlier == skill) {
            return Err(ProficiencyError::DuplicateSkill(*skill));
        }
    }
    Ok(found)
}

pub fn proficiencies(
    character: &Character,
    races: &RaceCatalog,
    backgrounds: &BackgroundCatalog,
    classes: &ClassCatalog,
) -> Result<Proficiencies, ProficiencyError> {
    let starting = starting_class(character).map_err(ProficiencyError::Class)?;
    let skills = skill_sources(character, races, backgrounds, classes)?
        .into_iter()
        .map(|(skill, _)| skill)
        .collect();
    let saving_throws = selected_class(starting, classes)
        .map_err(ProficiencyError::Class)?
        .saving_throws
        .clone();
    Ok(Proficiencies {
        saving_throws,
        skills,
    })
}

pub fn character_level(character: &Character) -> u32 {
    character.classes.iter().map(|c| c.level).sum()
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
    let mut improvements: Vec<[Ability; 2]> = Vec::new();
    for selection in &character.classes {
        improvements
            .extend_from_slice(class_improvements(selection, classes).map_err(ScoreError::Class)?);
    }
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
        let mut defenses: Vec<_> = character
            .classes
            .iter()
            .flat_map(|selection| unarmored_defenses(selection, classes))
            .collect();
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
    use dungeoneer_types::character::background::{BackgroundSelection, CustomBackground};
    use dungeoneer_types::character::class::ClassSelection;
    use dungeoneer_types::character::race::RaceSelection;

    fn character(race: &str, subrace: Option<&str>, str: i64) -> Character {
        let mut character = Character {
            race: RaceSelection {
                race: race.to_string(),
                subrace: subrace.map(str::to_string),
                ..Default::default()
            },
            classes: vec![ClassSelection::default()],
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
        thorin.classes[0].class = "fighter".to_string();
        thorin.classes[0].level = 6;
        thorin.classes[0].ability_score_improvements =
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
        thorin.classes[0].class = "fighter".to_string();
        thorin.classes[0].level = 4;
        thorin.classes[0].ability_score_improvements = vec![[Ability::Str, Ability::Str]];
        assert_eq!(
            ability_scores(&thorin, &catalog.races, &catalog.classes),
            Err(ScoreError::AboveMaximum(Ability::Str))
        );
    }

    #[test]
    fn too_many_improvements_for_the_level() {
        let catalog = Catalog::load().unwrap();
        let mut thorin = character("dwarf", Some("hill-dwarf"), 15);
        thorin.classes[0].class = "fighter".to_string();
        thorin.classes[0].level = 3;
        thorin.classes[0].ability_score_improvements = vec![[Ability::Str, Ability::Str]];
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
        sorcerer.classes[0].class = "sorcerer".to_string();
        sorcerer.classes[0].subclass = Some("draconic".to_string());
        sorcerer.classes[0].level = 1;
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
        wizard.classes[0].class = "wizard".to_string();
        wizard.classes[0].level = 1;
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
        sorcerer.classes[0].class = "sorcerer".to_string();
        sorcerer.classes[0].level = 1;
        assert_eq!(ac(&sorcerer), 11);
        sorcerer.classes[0].subclass = Some("draconic".to_string());
        assert_eq!(ac(&sorcerer), 13 + 1);
        wear(&mut sorcerer, &catalog.items, "shield");
        assert_eq!(ac(&sorcerer), 13 + 1 + 2);
        wear(&mut sorcerer, &catalog.items, "chain-mail");
        assert_eq!(ac(&sorcerer), 16 + 2);

        let mut monk = character("human", None, 10);
        monk.classes[0].class = "monk".to_string();
        assert_eq!(ac(&monk), 10 + 1 + 1);
        wear(&mut monk, &catalog.items, "shield");
        assert_eq!(ac(&monk), 10 + 1 + 2);

        let mut barbarian = character("human", None, 10);
        barbarian.classes[0].class = "barbarian".to_string();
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
        fighter.classes[0].level = 5;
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
        fighter.classes = vec![ClassSelection {
            class: "fighter".to_string(),
            subclass: None,
            level: 1,
            skill_choices: vec![Skill::Athletics, Skill::Perception],
            ability_score_improvements: Vec::new(),
            hit_point_rolls: Vec::new(),
            spells: Default::default(),
        }];
        let proficiencies = proficiencies(
            &fighter,
            &catalog.races,
            &catalog.backgrounds,
            &catalog.classes,
        )
        .unwrap();
        assert_eq!(proficiencies.saving_throws, [Ability::Str, Ability::Con]);
        assert_eq!(proficiencies.skills, [Skill::Athletics, Skill::Perception]);
    }

    #[test]
    fn multiclass_proficiencies() {
        let catalog = Catalog::load().unwrap();
        let mut rogue = character("human", None, 10);
        rogue.classes = vec![
            ClassSelection {
                class: "rogue".to_string(),
                level: 3,
                skill_choices: vec![
                    Skill::Stealth,
                    Skill::Acrobatics,
                    Skill::Deception,
                    Skill::Perception,
                ],
                ..Default::default()
            },
            ClassSelection {
                class: "bard".to_string(),
                level: 2,
                skill_choices: vec![Skill::Performance],
                ..Default::default()
            },
        ];
        let found = proficiencies(
            &rogue,
            &catalog.races,
            &catalog.backgrounds,
            &catalog.classes,
        )
        .unwrap();
        assert_eq!(found.saving_throws, [Ability::Dex, Ability::Int]);
        assert_eq!(found.skills.len(), 5);
        assert!(found.skills.contains(&Skill::Performance));
        assert_eq!(character_level(&rogue), 5);
        assert_eq!(proficiency_bonus(character_level(&rogue)), 3);

        rogue.classes[1].skill_choices = vec![Skill::Stealth];
        assert_eq!(
            proficiencies(
                &rogue,
                &catalog.races,
                &catalog.backgrounds,
                &catalog.classes
            ),
            Err(ProficiencyError::DuplicateSkill(Skill::Stealth))
        );
        rogue.classes[1].skill_choices = vec![Skill::Performance, Skill::History];
        assert_eq!(
            proficiencies(
                &rogue,
                &catalog.races,
                &catalog.backgrounds,
                &catalog.classes
            ),
            Err(ProficiencyError::Class(ClassError::WrongNumberOfChoices {
                expected: 1,
                got: 2
            }))
        );
    }

    fn sorcerer(race: &str, subrace: Option<&str>) -> Character {
        let mut sorcerer = character(race, subrace, 10);
        sorcerer.classes = vec![ClassSelection {
            class: "sorcerer".to_string(),
            level: 1,
            skill_choices: vec![Skill::Arcana, Skill::Deception],
            ..Default::default()
        }];
        sorcerer
    }

    #[test]
    fn proficiencies_from_race_background_and_class() {
        let catalog = Catalog::load().unwrap();
        let mut elf = sorcerer("elf", Some("high-elf"));
        let found =
            proficiencies(&elf, &catalog.races, &catalog.backgrounds, &catalog.classes).unwrap();
        assert_eq!(
            found.skills,
            [Skill::Perception, Skill::Arcana, Skill::Deception]
        );

        elf.background = Some(BackgroundSelection::Custom(CustomBackground {
            name: "Sage".to_string(),
            skills: vec![Skill::History, Skill::Performance],
            feature: None,
        }));
        let found =
            skill_sources(&elf, &catalog.races, &catalog.backgrounds, &catalog.classes).unwrap();
        let race = SkillFrom::Race("Keen Senses".to_string());
        let background = SkillFrom::Background("Sage".to_string());
        let class = SkillFrom::Class("Sorcerer".to_string());
        assert_eq!(
            found,
            [
                (Skill::Perception, race),
                (Skill::History, background.clone()),
                (Skill::Performance, background),
                (Skill::Arcana, class.clone()),
                (Skill::Deception, class)
            ]
        );
    }

    #[test]
    fn srd_background_skills_come_from_the_catalog() {
        let catalog = Catalog::load().unwrap();
        let mut human = sorcerer("human", None);
        human.background = Some(BackgroundSelection::Srd("acolyte".to_string()));
        let found = skill_sources(
            &human,
            &catalog.races,
            &catalog.backgrounds,
            &catalog.classes,
        )
        .unwrap();
        let acolyte = SkillFrom::Background("Acolyte".to_string());
        assert_eq!(
            found[..2],
            [
                (Skill::Insight, acolyte.clone()),
                (Skill::Religion, acolyte)
            ]
        );
        human.background = Some(BackgroundSelection::Srd("sage".to_string()));
        assert_eq!(
            proficiencies(
                &human,
                &catalog.races,
                &catalog.backgrounds,
                &catalog.classes
            ),
            Err(ProficiencyError::Background(
                BackgroundError::UnknownBackground("sage".to_string())
            ))
        );
    }

    #[test]
    fn a_skill_from_two_places_is_an_error() {
        let catalog = Catalog::load().unwrap();
        let mut elf = sorcerer("elf", None);
        elf.background = Some(BackgroundSelection::Custom(CustomBackground {
            name: "Sage".to_string(),
            skills: vec![Skill::Perception],
            feature: None,
        }));
        assert_eq!(
            proficiencies(&elf, &catalog.races, &catalog.backgrounds, &catalog.classes),
            Err(ProficiencyError::DuplicateSkill(Skill::Perception))
        );
        let mut human = sorcerer("human", None);
        human.background = Some(BackgroundSelection::Custom(CustomBackground {
            name: "Sage".to_string(),
            skills: vec![Skill::Arcana],
            feature: None,
        }));
        assert_eq!(
            proficiencies(
                &human,
                &catalog.races,
                &catalog.backgrounds,
                &catalog.classes
            ),
            Err(ProficiencyError::DuplicateSkill(Skill::Arcana))
        );
    }

    #[test]
    fn improvements_follow_each_class_level() {
        let catalog = Catalog::load().unwrap();
        let mut thorin = character("human", None, 15);
        thorin.classes = vec![
            ClassSelection {
                class: "fighter".to_string(),
                level: 4,
                ability_score_improvements: vec![[Ability::Str, Ability::Str]],
                ..Default::default()
            },
            ClassSelection {
                class: "wizard".to_string(),
                level: 4,
                ability_score_improvements: vec![[Ability::Int, Ability::Con]],
                ..Default::default()
            },
        ];
        let scores = ability_scores(&thorin, &catalog.races, &catalog.classes).unwrap();
        assert_eq!(
            (scores.str, scores.int, scores.con),
            (15 + 1 + 2, 8 + 1 + 1, 14 + 1 + 1)
        );

        thorin.classes[1].level = 3;
        assert_eq!(
            ability_scores(&thorin, &catalog.races, &catalog.classes),
            Err(ScoreError::Class(ClassError::TooManyImprovements {
                allowed: 0,
                got: 1
            }))
        );
    }

    #[test]
    fn best_unarmored_defense_of_all_classes() {
        let catalog = Catalog::load().unwrap();
        let mut monk = character("human", None, 10);
        monk.base_scores.wis = 16;
        monk.base_scores.con = 12;
        monk.classes = ["monk", "barbarian"]
            .map(|class| ClassSelection {
                class: class.to_string(),
                level: 1,
                ..Default::default()
            })
            .to_vec();
        let scores = monk.base_scores;
        assert_eq!(
            armor_class(&monk, &catalog.items, &catalog.classes, &scores),
            10 + 1 + 3
        );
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
