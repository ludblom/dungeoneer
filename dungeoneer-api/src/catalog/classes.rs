use dungeoneer_types::character::class::{Class, ClassLevel, Subclass};
use std::collections::HashMap;

const CLASSES_JSON: &str = include_str!("../../data/5e-SRD-Classes.json");
const SUBCLASSES_JSON: &str = include_str!("../../data/5e-SRD-Subclasses.json");
const LEVELS_JSON: &str = include_str!("../../data/5e-SRD-Levels.json");

pub struct ClassCatalog {
    classes: HashMap<String, Class>,
    subclasses: HashMap<String, Subclass>,
    levels: Vec<ClassLevel>,
}

impl ClassCatalog {
    pub fn load() -> Result<ClassCatalog, serde_json::Error> {
        ClassCatalog::from_json(CLASSES_JSON, SUBCLASSES_JSON, LEVELS_JSON)
    }

    pub fn from_json(
        classes_json: &str,
        subclasses_json: &str,
        levels_json: &str,
    ) -> Result<ClassCatalog, serde_json::Error> {
        let classes: Vec<Class> = serde_json::from_str(classes_json)?;
        let subclasses: Vec<Subclass> = serde_json::from_str(subclasses_json)?;
        let mut levels: Vec<ClassLevel> = serde_json::from_str(levels_json)?;
        levels.sort_by_key(|l| l.level);
        Ok(ClassCatalog {
            levels,
            classes: classes.into_iter().map(|c| (c.index.clone(), c)).collect(),
            subclasses: subclasses
                .into_iter()
                .map(|s| (s.index.clone(), s))
                .collect(),
        })
    }

    pub fn class(&self, index: &str) -> Option<&Class> {
        self.classes.get(index)
    }

    pub fn all_classes(&self) -> Vec<&Class> {
        let mut classes: Vec<&Class> = self.classes.values().collect();
        classes.sort_by(|a, b| a.name.cmp(&b.name));
        classes
    }

    pub fn subclass(&self, index: &str) -> Option<&Subclass> {
        self.subclasses.get(index)
    }

    pub fn subclasses_of(&self, class: &str) -> Vec<&Subclass> {
        let mut subclasses: Vec<&Subclass> = self
            .subclasses
            .values()
            .filter(|s| s.class.index == class)
            .collect();
        subclasses.sort_by(|a, b| a.name.cmp(&b.name));
        subclasses
    }

    pub fn class_levels(&self, class: &str) -> Vec<&ClassLevel> {
        self.levels
            .iter()
            .filter(|l| l.subclass.is_none() && l.class.index == class)
            .collect()
    }

    pub fn subclass_levels(&self, subclass: &str) -> Vec<&ClassLevel> {
        self.levels
            .iter()
            .filter(|l| l.subclass.as_ref().is_some_and(|s| s.index == subclass))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeoneer_types::character::ability::Ability;
    use dungeoneer_types::character::class::ProficiencyOption;

    const TEST_JSON: &str = r#"[
        {
            "index": "wizard", "name": "Wizard", "hit_die": 6,
            "saving_throws": [
                { "index": "int", "name": "INT" },
                { "index": "wis", "name": "WIS" }
            ],
            "proficiencies": [{ "index": "daggers", "name": "Daggers" }],
            "proficiency_choices": [
                {
                    "choose": 2, "type": "proficiencies",
                    "from": { "option_set_type": "options_array", "options": [
                        { "option_type": "reference", "item": { "index": "skill-arcana", "name": "Skill: Arcana" } },
                        { "option_type": "reference", "item": { "index": "skill-history", "name": "Skill: History" } }
                    ] }
                }
            ]
        },
        {
            "index": "monk", "name": "Monk", "hit_die": 8,
            "saving_throws": [
                { "index": "str", "name": "STR" },
                { "index": "dex", "name": "DEX" }
            ],
            "proficiencies": [],
            "proficiency_choices": [
                {
                    "choose": 1, "type": "proficiencies",
                    "from": { "option_set_type": "options_array", "options": [
                        { "option_type": "choice", "choice": {
                            "choose": 1, "type": "proficiencies",
                            "from": { "option_set_type": "options_array", "options": [
                                { "option_type": "reference", "item": { "index": "brewers-supplies", "name": "Brewer's Supplies" } }
                            ] }
                        } }
                    ] }
                }
            ]
        }
    ]"#;

    const TEST_JSON_SUBCLASSES: &str = r#"[
        {
            "index": "evocation", "name": "Evocation",
            "class": { "index": "wizard", "name": "Wizard" },
            "subclass_flavor": "Arcane Tradition",
            "desc": ["You focus your study on magic that creates powerful elemental effects."]
        }
    ]"#;

    const TEST_JSON_LEVELS: &str = r#"[
        {
            "index": "wizard-4", "level": 4,
            "class": { "index": "wizard", "name": "Wizard" },
            "features": [{ "index": "wizard-ability-score-improvement-1", "name": "Ability Score Improvement" }]
        },
        {
            "index": "wizard-1", "level": 1,
            "class": { "index": "wizard", "name": "Wizard" },
            "features": [{ "index": "spellcasting-wizard", "name": "Spellcasting: Wizard" }]
        },
        {
            "index": "evocation-2", "level": 2,
            "class": { "index": "wizard", "name": "Wizard" },
            "subclass": { "index": "evocation", "name": "Evocation" },
            "features": [{ "index": "evocation-savant", "name": "Evocation Savant" }]
        }
    ]"#;

    fn test_catalog() -> ClassCatalog {
        ClassCatalog::from_json(TEST_JSON, TEST_JSON_SUBCLASSES, TEST_JSON_LEVELS).unwrap()
    }

    #[test]
    fn levels_of_class_and_subclass() {
        let catalog = test_catalog();
        let levels: Vec<u32> = catalog
            .class_levels("wizard")
            .iter()
            .map(|l| l.level)
            .collect();
        assert_eq!(levels, [1, 4]);
        let evocation = catalog.subclass_levels("evocation");
        assert_eq!(evocation.len(), 1);
        assert_eq!(evocation[0].features[0].index, "evocation-savant");
        assert!(catalog.class_levels("monk").is_empty());
    }

    #[test]
    fn subclasses_belong_to_their_class() {
        let catalog = test_catalog();
        let names: Vec<&str> = catalog
            .subclasses_of("wizard")
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, ["Evocation"]);
        assert!(catalog.subclasses_of("monk").is_empty());
        assert_eq!(
            catalog.subclass("evocation").unwrap().subclass_flavor,
            "Arcane Tradition"
        );
    }

    #[test]
    fn finds_class_by_index() {
        let catalog = test_catalog();
        let wizard = catalog.class("wizard").unwrap();
        assert_eq!(wizard.name, "Wizard");
        assert_eq!(wizard.hit_die, 6);
        assert_eq!(wizard.saving_throws, [Ability::Int, Ability::Wis]);
        assert!(catalog.class("artificer").is_none());
    }

    #[test]
    fn nested_choice() {
        let monk = test_catalog().class("monk").unwrap().clone();
        let ProficiencyOption::Choice { choice } = &monk.proficiency_choices[0].from.options[0]
        else {
            panic!("expected a nested choice");
        };
        assert_eq!(choice.choose, 1);
    }

    #[test]
    fn all_classes_sorted() {
        let catalog = test_catalog();
        let names: Vec<&str> = catalog
            .all_classes()
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["Monk", "Wizard"]);
    }

    #[test]
    fn real_data_loads() {
        let catalog = ClassCatalog::load().expect("SRD class data should parse");
        assert!(catalog.class("fighter").is_some());
        assert!(catalog.class("wizard").is_some());
        for class in catalog.all_classes() {
            for subclass in catalog.subclasses_of(&class.index) {
                assert_eq!(subclass.class.index, class.index);
            }
        }
        assert_eq!(
            catalog.subclass("draconic").unwrap().class.index,
            "sorcerer"
        );
    }
}
