use std::fmt;

use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::class::{ClassSelection, ClassSpecific};
use dungeoneer_types::character::Character;

use crate::catalog::{ClassCatalog, RaceCatalog};
use crate::character::ability::ability_modifier;
use crate::character::character_level;
use crate::character::class::class_name;
use crate::character::race::{race_name, racial_traits};

const UNLIMITED: u32 = 9999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    ShortRest,
    LongRest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    pub index: String,
    pub name: String,
    pub source: String,
    pub maximum: Option<u32>,
    pub used: u32,
    pub recovery: Recovery,
    pub detail: Option<String>,
}

impl Resource {
    fn new(index: &str, name: &str, source: &str, maximum: u32, recovery: Recovery) -> Resource {
        Resource {
            index: index.to_string(),
            name: name.to_string(),
            source: source.to_string(),
            maximum: (maximum < UNLIMITED).then_some(maximum),
            used: 0,
            recovery,
            detail: None,
        }
    }

    fn with_detail(mut self, detail: String) -> Resource {
        self.detail = Some(detail);
        self
    }
}

pub fn remaining(resource: &Resource) -> Option<u32> {
    resource
        .maximum
        .map(|maximum| maximum.saturating_sub(resource.used))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceError {
    UnknownResource(String),
    ZeroAmount,
    NotEnough { resource: String, remaining: u32 },
    NoneUsed(String),
}

impl fmt::Display for ResourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResourceError::UnknownResource(index) => write!(f, "you don't have '{index}'"),
            ResourceError::ZeroAmount => write!(f, "the amount must be at least 1"),
            ResourceError::NotEnough {
                resource,
                remaining,
            } => write!(f, "only {remaining} '{resource}' left"),
            ResourceError::NoneUsed(index) => write!(f, "no '{index}' has been used"),
        }
    }
}

impl std::error::Error for ResourceError {}

fn class_specific<'a>(
    selection: &ClassSelection,
    classes: &'a ClassCatalog,
) -> Option<&'a ClassSpecific> {
    classes
        .class_levels(&selection.class)
        .into_iter()
        .find(|level| level.level == selection.level)
        .and_then(|level| level.class_specific.as_ref())
}

fn class_resources(
    selection: &ClassSelection,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Vec<Resource> {
    use Recovery::*;
    let source = class_name(selection, classes);
    let source = source.as_str();
    let level = selection.level;
    let data = class_specific(selection, classes)
        .cloned()
        .unwrap_or_default();
    let cha = ability_modifier(scores, Ability::Cha);
    let at_least_one = |value: i64| value.max(1) as u32;
    let mut found = Vec::new();
    match selection.class.as_str() {
        "barbarian" => {
            let rage = Resource::new(
                "rage",
                "Rage",
                source,
                data.rage_count.unwrap_or(0),
                LongRest,
            );
            found.push(match data.rage_damage_bonus {
                Some(bonus) => rage.with_detail(format!("+{bonus} melee damage")),
                None => rage,
            });
        }
        "bard" => {
            let recovery = if level >= 5 { ShortRest } else { LongRest };
            let inspiration = Resource::new(
                "bardic-inspiration",
                "Bardic Inspiration",
                source,
                at_least_one(cha),
                recovery,
            );
            found.push(match data.bardic_inspiration_die {
                Some(die) => inspiration.with_detail(format!("d{die}")),
                None => inspiration,
            });
        }
        "cleric" => found.push(Resource::new(
            "channel-divinity",
            "Channel Divinity",
            source,
            data.channel_divinity_charges.unwrap_or(0),
            ShortRest,
        )),
        "druid" => {
            let uses = match level {
                0..=1 => 0,
                2..=19 => 2,
                _ => UNLIMITED,
            };
            found.push(Resource::new(
                "wild-shape",
                "Wild Shape",
                source,
                uses,
                ShortRest,
            ));
        }
        "fighter" => {
            found.push(
                Resource::new("second-wind", "Second Wind", source, 1, ShortRest)
                    .with_detail(format!("1d10+{level} HP")),
            );
            found.push(Resource::new(
                "action-surge",
                "Action Surge",
                source,
                data.action_surges.unwrap_or(0),
                ShortRest,
            ));
            found.push(Resource::new(
                "indomitable",
                "Indomitable",
                source,
                data.indomitable_uses.unwrap_or(0),
                LongRest,
            ));
        }
        "monk" => found.push(Resource::new(
            "ki",
            "Ki Points",
            source,
            data.ki_points.unwrap_or(0),
            ShortRest,
        )),
        "paladin" => {
            found.push(Resource::new(
                "divine-sense",
                "Divine Sense",
                source,
                at_least_one(1 + cha),
                LongRest,
            ));
            found.push(
                Resource::new("lay-on-hands", "Lay on Hands", source, 5 * level, LongRest)
                    .with_detail("pool of HP".to_string()),
            );
            found.push(Resource::new(
                "channel-divinity",
                "Channel Divinity",
                source,
                u32::from(level >= 3),
                ShortRest,
            ));
        }
        "sorcerer" => found.push(Resource::new(
            "sorcery-points",
            "Sorcery Points",
            source,
            data.sorcery_points.unwrap_or(0),
            LongRest,
        )),
        "warlock" => {
            let arcana = [
                (6, data.mystic_arcanum_level_6),
                (7, data.mystic_arcanum_level_7),
                (8, data.mystic_arcanum_level_8),
                (9, data.mystic_arcanum_level_9),
            ];
            for (spell_level, uses) in arcana {
                found.push(Resource::new(
                    &format!("mystic-arcanum-{spell_level}"),
                    &format!("Mystic Arcanum ({spell_level}th)"),
                    source,
                    uses.unwrap_or(0),
                    LongRest,
                ));
            }
        }
        "wizard" => {
            let recovery = Resource::new("arcane-recovery", "Arcane Recovery", source, 1, LongRest);
            found.push(match data.arcane_recovery_levels {
                Some(levels) => recovery.with_detail(format!("up to {levels} slot levels")),
                None => recovery,
            });
        }
        _ => {}
    }
    found.retain(|r| r.maximum != Some(0));
    found
}

fn racial_resources(character: &Character, races: &RaceCatalog) -> Vec<Resource> {
    use Recovery::*;
    let source = race_name(&character.race, races);
    let dice = match character_level(character) {
        0..=5 => 2,
        6..=10 => 3,
        11..=15 => 4,
        _ => 5,
    };
    racial_traits(&character.race, races)
        .iter()
        .filter_map(|t| match t.index.as_str() {
            "breath-weapon" => Some(
                Resource::new("breath-weapon", "Breath Weapon", &source, 1, ShortRest)
                    .with_detail(format!("{dice}d6")),
            ),
            "relentless-endurance" => Some(Resource::new(
                "relentless-endurance",
                "Relentless Endurance",
                &source,
                1,
                LongRest,
            )),
            _ => None,
        })
        .collect()
}

pub fn resources(
    character: &Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Vec<Resource> {
    let mut found: Vec<Resource> = Vec::new();
    let all = character
        .classes
        .iter()
        .flat_map(|selection| class_resources(selection, classes, scores))
        .chain(racial_resources(character, races));
    for resource in all {
        match found.iter_mut().find(|r| r.index == resource.index) {
            Some(existing) => {
                if resource.maximum > existing.maximum {
                    *existing = resource;
                }
            }
            None => found.push(resource),
        }
    }
    for resource in &mut found {
        let used = character
            .expended_resources
            .get(&resource.index)
            .copied()
            .unwrap_or(0);
        resource.used = match resource.maximum {
            Some(maximum) => used.min(maximum),
            None => 0,
        };
    }
    found
}

fn find(found: Vec<Resource>, index: &str) -> Result<Resource, ResourceError> {
    found
        .into_iter()
        .find(|r| r.index == index)
        .ok_or_else(|| ResourceError::UnknownResource(index.to_string()))
}

pub fn use_resource(
    character: &mut Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
    index: &str,
    amount: u32,
) -> Result<(), ResourceError> {
    if amount == 0 {
        return Err(ResourceError::ZeroAmount);
    }
    let resource = find(resources(character, races, classes, scores), index)?;
    let Some(left) = remaining(&resource) else {
        return Ok(());
    };
    if amount > left {
        return Err(ResourceError::NotEnough {
            resource: index.to_string(),
            remaining: left,
        });
    }
    character
        .expended_resources
        .insert(index.to_string(), resource.used + amount);
    Ok(())
}

pub fn restore_resource(
    character: &mut Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
    index: &str,
    amount: u32,
) -> Result<(), ResourceError> {
    if amount == 0 {
        return Err(ResourceError::ZeroAmount);
    }
    let resource = find(resources(character, races, classes, scores), index)?;
    if resource.used == 0 {
        return Err(ResourceError::NoneUsed(index.to_string()));
    }
    let used = resource.used.saturating_sub(amount);
    if used == 0 {
        character.expended_resources.remove(index);
    } else {
        character.expended_resources.insert(index.to_string(), used);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use dungeoneer_types::character::race::RaceSelection;

    fn character(race: &str, classes: &[(&str, u32)]) -> Character {
        Character {
            race: RaceSelection {
                race: race.to_string(),
                ..Default::default()
            },
            classes: classes
                .iter()
                .map(|&(class, level)| ClassSelection {
                    class: class.to_string(),
                    level,
                    ..Default::default()
                })
                .collect(),
            base_scores: AbilityScores {
                str: 10,
                dex: 10,
                con: 10,
                int: 10,
                wis: 10,
                cha: 16,
            },
            ..Default::default()
        }
    }

    fn all(character: &Character) -> Vec<Resource> {
        let catalog = Catalog::load().unwrap();
        resources(
            character,
            &catalog.races,
            &catalog.classes,
            &character.base_scores,
        )
    }

    fn summary(character: &Character) -> Vec<(String, Option<u32>, Recovery)> {
        all(character)
            .into_iter()
            .map(|r| (r.index, r.maximum, r.recovery))
            .collect()
    }

    fn get(character: &Character, index: &str) -> Resource {
        all(character)
            .into_iter()
            .find(|r| r.index == index)
            .unwrap()
    }

    #[test]
    fn class_resources_follow_the_level_data() {
        use Recovery::*;
        let s = |v: &str, m: Option<u32>, r: Recovery| (v.to_string(), m, r);
        assert_eq!(
            summary(&character("human", &[("sorcerer", 13)])),
            [s("sorcery-points", Some(13), LongRest)]
        );
        assert!(summary(&character("human", &[("sorcerer", 1)])).is_empty());
        assert_eq!(
            summary(&character("human", &[("fighter", 17)])),
            [
                s("second-wind", Some(1), ShortRest),
                s("action-surge", Some(2), ShortRest),
                s("indomitable", Some(3), LongRest)
            ]
        );
        assert_eq!(
            summary(&character("human", &[("monk", 5)])),
            [s("ki", Some(5), ShortRest)]
        );
        assert_eq!(
            summary(&character("human", &[("barbarian", 20)])),
            [s("rage", None, LongRest)]
        );
        assert_eq!(
            get(&character("human", &[("barbarian", 9)]), "rage")
                .detail
                .as_deref(),
            Some("+3 melee damage")
        );
        assert_eq!(
            summary(&character("human", &[("warlock", 13)])),
            [
                s("mystic-arcanum-6", Some(1), LongRest),
                s("mystic-arcanum-7", Some(1), LongRest)
            ]
        );
    }

    #[test]
    fn charisma_and_level_based_resources() {
        use Recovery::*;
        let bard = character("human", &[("bard", 4)]);
        assert_eq!(get(&bard, "bardic-inspiration").maximum, Some(3));
        assert_eq!(get(&bard, "bardic-inspiration").recovery, LongRest);
        let bard = character("human", &[("bard", 5)]);
        assert_eq!(get(&bard, "bardic-inspiration").recovery, ShortRest);
        assert_eq!(
            get(&bard, "bardic-inspiration").detail.as_deref(),
            Some("d8")
        );

        let paladin = character("human", &[("paladin", 3)]);
        assert_eq!(get(&paladin, "divine-sense").maximum, Some(1 + 3));
        assert_eq!(get(&paladin, "lay-on-hands").maximum, Some(15));
        assert_eq!(get(&paladin, "channel-divinity").maximum, Some(1));
        assert!(summary(&character("human", &[("paladin", 2)]))
            .iter()
            .all(|(index, _, _)| index != "channel-divinity"));
    }

    #[test]
    fn channel_divinity_from_two_classes_does_not_add_up() {
        let both = character("human", &[("cleric", 6), ("paladin", 3)]);
        let channel: Vec<Resource> = all(&both)
            .into_iter()
            .filter(|r| r.index == "channel-divinity")
            .collect();
        assert_eq!(channel.len(), 1);
        assert_eq!(channel[0].maximum, Some(2));
    }

    #[test]
    fn racial_resources() {
        let dragonborn = character("dragonborn", &[("fighter", 6)]);
        let breath = get(&dragonborn, "breath-weapon");
        assert_eq!(
            (breath.maximum, breath.detail.as_deref()),
            (Some(1), Some("3d6"))
        );
        assert_eq!(breath.recovery, Recovery::ShortRest);
        assert_eq!(
            get(
                &character("half-orc", &[("fighter", 1)]),
                "relentless-endurance"
            )
            .maximum,
            Some(1)
        );
    }

    #[test]
    fn using_and_restoring() {
        let catalog = Catalog::load().unwrap();
        let mut monk = character("human", &[("monk", 5)]);
        let scores = monk.base_scores;
        let spend = |monk: &mut Character, amount| {
            use_resource(
                monk,
                &catalog.races,
                &catalog.classes,
                &scores,
                "ki",
                amount,
            )
        };
        spend(&mut monk, 3).unwrap();
        assert_eq!(remaining(&get(&monk, "ki")), Some(2));
        assert_eq!(
            spend(&mut monk, 3),
            Err(ResourceError::NotEnough {
                resource: "ki".to_string(),
                remaining: 2
            })
        );
        assert_eq!(spend(&mut monk, 0), Err(ResourceError::ZeroAmount));
        assert_eq!(
            use_resource(
                &mut monk,
                &catalog.races,
                &catalog.classes,
                &scores,
                "rage",
                1
            ),
            Err(ResourceError::UnknownResource("rage".to_string()))
        );
        restore_resource(
            &mut monk,
            &catalog.races,
            &catalog.classes,
            &scores,
            "ki",
            10,
        )
        .unwrap();
        assert!(monk.expended_resources.is_empty());
        assert_eq!(
            restore_resource(
                &mut monk,
                &catalog.races,
                &catalog.classes,
                &scores,
                "ki",
                1
            ),
            Err(ResourceError::NoneUsed("ki".to_string()))
        );
    }

    #[test]
    fn unlimited_resources_are_never_used_up() {
        let catalog = Catalog::load().unwrap();
        let mut barbarian = character("human", &[("barbarian", 20)]);
        let scores = barbarian.base_scores;
        use_resource(
            &mut barbarian,
            &catalog.races,
            &catalog.classes,
            &scores,
            "rage",
            5,
        )
        .unwrap();
        assert!(barbarian.expended_resources.is_empty());
    }
}
