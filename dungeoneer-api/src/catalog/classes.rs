use dungeoneer_types::character::class::Class;
use std::collections::HashMap;

const CLASSES_JSON: &str = include_str!("../../data/5e-SRD-Classes.json");

pub struct ClassCatalog {
    classes: HashMap<String, Class>,
}

impl ClassCatalog {
    pub fn load() -> Result<ClassCatalog, serde_json::Error> {
        ClassCatalog::from_json(CLASSES_JSON)
    }

    pub fn from_json(classes_json: &str) -> Result<ClassCatalog, serde_json::Error> {
        let classes: Vec<Class> = serde_json::from_str(classes_json)?;
        Ok(ClassCatalog {
            classes: classes.into_iter().map(|c| (c.index.clone(), c)).collect(),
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

    fn test_catalog() -> ClassCatalog {
        ClassCatalog::from_json(TEST_JSON).unwrap()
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
    }
}
