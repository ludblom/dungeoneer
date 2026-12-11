use dungeoneer_types::character::ability::AbilityScores;
use dungeoneer_types::character::hit_points::HitPoints;
use dungeoneer_types::character::resources::Recovery;
use dungeoneer_types::character::spellcasting::ExpendedSlots;
use dungeoneer_types::character::Character;

use crate::catalog::{ClassCatalog, RaceCatalog};
use crate::character::resources::resources;

pub fn short_rest(
    character: &mut Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Vec<String> {
    character.expended_slots.pact_slots = 0;
    let mut restored = Vec::new();
    for resource in resources(character, races, classes, scores) {
        if resource.recovery == Recovery::ShortRest
            && character
                .expended_resources
                .remove(&resource.index)
                .is_some()
        {
            restored.push(resource.name);
        }
    }
    restored
}

pub fn long_rest(character: &mut Character) {
    character.hit_points = HitPoints::default();
    character.expended_slots = ExpendedSlots::default();
    character.expended_resources.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use dungeoneer_types::character::class::ClassSelection;

    fn tired() -> Character {
        Character {
            classes: vec![ClassSelection {
                class: "fighter".to_string(),
                level: 17,
                ..Default::default()
            }],
            hit_points: HitPoints {
                damage_taken: 12,
                temporary: 4,
                ..Default::default()
            },
            expended_slots: ExpendedSlots {
                spell_slots: [2, 1, 0, 0, 0, 0, 0, 0, 0],
                pact_slots: 2,
            },
            expended_resources: [("action-surge", 2), ("indomitable", 1)]
                .map(|(k, v)| (k.to_string(), v))
                .into(),
            ..Default::default()
        }
    }

    #[test]
    fn short_rest_restores_pact_slots_and_short_rest_resources() {
        let catalog = Catalog::load().unwrap();
        let mut character = tired();
        let scores = character.base_scores;
        let restored = short_rest(&mut character, &catalog.races, &catalog.classes, &scores);
        assert_eq!(restored, ["Action Surge"]);
        assert_eq!(character.expended_slots.pact_slots, 0);
        assert_eq!(character.expended_slots.spell_slots[0], 2);
        assert_eq!(character.hit_points.damage_taken, 12);
        assert_eq!(character.expended_resources.get("indomitable"), Some(&1));
        assert!(!character.expended_resources.contains_key("action-surge"));
    }

    #[test]
    fn long_rest_restores_everything() {
        let mut character = tired();
        long_rest(&mut character);
        assert_eq!(character.hit_points, HitPoints::default());
        assert_eq!(character.expended_slots, ExpendedSlots::default());
        assert!(character.expended_resources.is_empty());
    }
}
