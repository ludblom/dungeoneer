use std::collections::HashMap;

use dungeoneer_types::character::race::{Race, Subrace, Trait};

const RACES_JSON: &str = include_str!("../../data/5e-SRD-Races.json");
const SUBRACES_JSON: &str = include_str!("../../data/5e-SRD-Subraces.json");
const TRAITS_JSON: &str = include_str!("../../data/5e-SRD-Traits.json");

pub struct RaceCatalog {
    races: HashMap<String, Race>,
    subraces: HashMap<String, Subrace>,
    traits: HashMap<String, Trait>,
}

impl RaceCatalog {
    pub fn load() -> Result<RaceCatalog, serde_json::Error> {
        RaceCatalog::from_json(RACES_JSON, SUBRACES_JSON, TRAITS_JSON)
    }

    pub fn from_json(
        races_json: &str,
        subraces_json: &str,
        traits_json: &str,
    ) -> Result<RaceCatalog, serde_json::Error> {
        let races: Vec<Race> = serde_json::from_str(races_json)?;
        let subraces: Vec<Subrace> = serde_json::from_str(subraces_json)?;
        let traits: Vec<Trait> = serde_json::from_str(traits_json)?;

        Ok(RaceCatalog {
            races: races.into_iter().map(|r| (r.index.clone(), r)).collect(),
            subraces: subraces.into_iter().map(|s| (s.index.clone(), s)).collect(),
            traits: traits.into_iter().map(|t| (t.index.clone(), t)).collect(),
        })
    }

    pub fn race(&self, index: &str) -> Option<&Race> {
        self.races.get(index)
    }

    pub fn all_races(&self) -> Vec<&Race> {
        let mut races: Vec<&Race> = self.races.values().collect();
        races.sort_by(|a, b| a.name.cmp(&b.name));
        races
    }

    pub fn subrace(&self, index: &str) -> Option<&Subrace> {
        self.subraces.get(index)
    }

    pub fn subraces_of(&self, race: &str) -> Vec<&Subrace> {
        let mut subraces: Vec<&Subrace> = self
            .subraces
            .values()
            .filter(|s| s.race.index == race)
            .collect();
        subraces.sort_by(|a, b| a.name.cmp(&b.name));
        subraces
    }

    pub fn race_trait(&self, index: &str) -> Option<&Trait> {
        self.traits.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeoneer_types::character::ability::Ability;
    use dungeoneer_types::character::race::Size;

    const TEST_JSON_RACES: &str = r#"[
        {
            "index": "dwarf", "name": "Dwarf", "speed": 25, "size": "Medium",
            "ability_bonuses": [
                { "ability_score": { "index": "con", "name": "CON" }, "bonus": 2 }
            ],
            "languages": [{ "index": "common", "name": "Common" }],
            "traits": [{ "index": "darkvision", "name": "Darkvision" }],
            "subraces": [{ "index": "hill-dwarf", "name": "Hill Dwarf" }],
            "age": "", "alignment": "", "size_description": "", "language_desc": ""
        },
        {
            "index": "half-elf", "name": "Half-Elf", "speed": 30, "size": "Medium",
            "ability_bonuses": [
                { "ability_score": { "index": "cha", "name": "CHA" }, "bonus": 2 }
            ],
            "ability_bonus_options": {
                "choose": 2, "type": "ability_bonuses",
                "from": { "option_set_type": "options_array", "options": [
                    { "option_type": "ability_bonus", "ability_score": { "index": "str", "name": "STR" }, "bonus": 1 },
                    { "option_type": "ability_bonus", "ability_score": { "index": "dex", "name": "DEX" }, "bonus": 1 }
                ] }
            },
            "languages": [{ "index": "common", "name": "Common" }],
            "language_options": {
                "choose": 1, "type": "languages",
                "from": { "option_set_type": "options_array", "options": [
                    { "option_type": "reference", "item": { "index": "dwarvish", "name": "Dwarvish" } }
                ] }
            },
            "traits": [], "subraces": [],
            "age": "", "alignment": "", "size_description": "", "language_desc": ""
        }
    ]"#;

    const TEST_JSON_SUBRACES: &str = r#"[
        {
            "index": "hill-dwarf", "name": "Hill Dwarf",
            "race": { "index": "dwarf", "name": "Dwarf" },
            "desc": "As a hill dwarf, you have keen senses.",
            "ability_bonuses": [
                { "ability_score": { "index": "wis", "name": "WIS" }, "bonus": 1 }
            ],
            "racial_traits": [{ "index": "dwarven-toughness", "name": "Dwarven Toughness" }]
        }
    ]"#;

    const TEST_JSON_TRAITS: &str = r#"[
        {
            "index": "darkvision", "name": "Darkvision",
            "races": [{ "index": "dwarf", "name": "Dwarf" }], "subraces": [],
            "desc": ["You can see in dim light within 60 feet of you."],
            "proficiencies": []
        }
    ]"#;

    fn test_catalog() -> RaceCatalog {
        RaceCatalog::from_json(TEST_JSON_RACES, TEST_JSON_SUBRACES, TEST_JSON_TRAITS).unwrap()
    }

    #[test]
    fn finds_race_by_index() {
        let catalog = test_catalog();
        let dwarf = catalog.race("dwarf").unwrap();
        assert_eq!(dwarf.name, "Dwarf");
        assert_eq!(dwarf.speed, 25);
        assert_eq!(dwarf.size, Size::Medium);
        assert_eq!(dwarf.ability_bonuses[0].ability, Ability::Con);
        assert_eq!(dwarf.ability_bonuses[0].bonus, 2);
        assert!(dwarf.ability_bonus_options.is_none());
        assert!(catalog.race("orc").is_none());
    }

    #[test]
    fn race_with_choices() {
        let half_elf = test_catalog().race("half-elf").unwrap().clone();
        let options = half_elf.ability_bonus_options.unwrap();
        assert_eq!(options.choose, 2);
        assert_eq!(options.from.options[1].ability, Ability::Dex);
        let languages = half_elf.language_options.unwrap();
        assert_eq!(languages.from.options[0].item.index, "dwarvish");
    }

    #[test]
    fn subraces_belong_to_their_race() {
        let catalog = test_catalog();
        let names: Vec<&str> = catalog
            .subraces_of("dwarf")
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["Hill Dwarf"]);
        assert!(catalog.subraces_of("half-elf").is_empty());
        assert_eq!(
            catalog.subrace("hill-dwarf").unwrap().ability_bonuses[0].ability,
            Ability::Wis
        );
    }

    #[test]
    fn all_races_sorted() {
        let catalog = test_catalog();
        let names: Vec<&str> = catalog
            .all_races()
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(names, ["Dwarf", "Half-Elf"]);
    }

    #[test]
    fn finds_trait() {
        let darkvision = test_catalog().race_trait("darkvision").unwrap().clone();
        assert_eq!(darkvision.name, "Darkvision");
    }

    #[test]
    fn real_data_loads() {
        let catalog = RaceCatalog::load().expect("SRD race data should parse");
        assert!(!catalog.all_races().is_empty());
        for race in catalog.all_races() {
            for subrace in &race.subraces {
                assert!(
                    catalog.subrace(&subrace.index).is_some(),
                    "{}",
                    subrace.index
                );
            }
            for t in &race.traits {
                assert!(catalog.race_trait(&t.index).is_some(), "{}", t.index);
            }
            for subrace in catalog.subraces_of(&race.index) {
                for t in &subrace.racial_traits {
                    assert!(catalog.race_trait(&t.index).is_some(), "{}", t.index);
                }
            }
        }
    }
}
