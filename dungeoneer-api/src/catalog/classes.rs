use dungeoneer_types::character::class::{Class, Subclass};
use std::collections::HashMap;

const CLASSES_JSON: &str = include_str!("../../data/5e-SRD-Classes.json");
const SUBCLASSES_JSON: &str = include_str!("../../data/5e-SRD-Subclasses.json");

pub struct ClassCatalog {
    classes: HashMap<String, Class>,
    subclasses: HashMap<String, Subclass>,
}

impl ClassCatalog {
    pub fn load() -> Result<ClassCatalog, serde_json::Error> {
        ClassCatalog::from_json(CLASSES_JSON, SUBCLASSES_JSON)
    }

    pub fn from_json(
        classes_json: &str,
        subclasses_json: &str,
    ) -> Result<ClassCatalog, serde_json::Error> {
        let classes: Vec<Class> = serde_json::from_str(classes_json)?;
        let subclasses: Vec<Subclass> = serde_json::from_str(subclasses_json)?;
        Ok(ClassCatalog {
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

    fn test_catalog() -> ClassCatalog {
        ClassCatalog::from_json(TEST_JSON, TEST_JSON_SUBCLASSES).unwrap()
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
