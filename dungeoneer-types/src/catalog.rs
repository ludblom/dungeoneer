use std::collections::HashMap;

use crate::armor::Armor;

const EQUIPMENT_JSON: &str = include_str!("../data/5e-SRD-Equipment.json");

pub struct Catalog {
    armor: HashMap<String, Armor>,
}

impl Catalog {
    pub fn load() -> Result<Catalog, serde_json::Error> {
        Catalog::from_json(EQUIPMENT_JSON)
    }

    pub fn from_json(json: &str) -> Result<Catalog, serde_json::Error> {
        let items: Vec<serde_json::Value> = serde_json::from_str(json)?;

        let mut armor = HashMap::new();
        for item in items {
            if item["equipment_category"]["index"] == "armor" {
                let a: Armor = serde_json::from_value(item)?;
                armor.insert(a.base.index.clone(), a);
            }
        }

        Ok(Catalog { armor })
    }

    pub fn armor(&self, index: &str) -> Option<&Armor> {
        self.armor.get(index)
    }

    pub fn all_armor(&self) -> impl Iterator<Item = &Armor> {
        self.armor.values()
    }

    pub fn search_armor(&self, query: &str) -> Vec<&Armor> {
        let query = query.to_lowercase();
        let mut found: Vec<&Armor> = self
            .all_armor()
            .filter(|a| a.base.name.to_lowercase().contains(&query))
            .collect();
        found.sort_by(|a, b| a.base.name.cmp(&b.base.name));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_JSON: &str = r#"[
        {
            "index": "ring-mail", "name": "Ring Mail",
            "equipment_category": { "index": "armor" },
            "armor_category": "Heavy",
            "armor_class": { "base": 14, "dex_bonus": false },
            "str_minimum": 0, "stealth_disadvantage": true,
            "cost": { "quantity": 30, "unit": "gp" }, "weight": 40
        },
        {
            "index": "chain-mail", "name": "Chain Mail",
            "equipment_category": { "index": "armor" },
            "armor_category": "Heavy",
            "armor_class": { "base": 16, "dex_bonus": false },
            "str_minimum": 13, "stealth_disadvantage": true,
            "cost": { "quantity": 75, "unit": "gp" }, "weight": 55
        },
        {
            "index": "leather-armor", "name": "Leather Armor",
            "equipment_category": { "index": "armor" },
            "armor_category": "Light",
            "armor_class": { "base": 11, "dex_bonus": true },
            "str_minimum": 0, "stealth_disadvantage": false,
            "cost": { "quantity": 10, "unit": "gp" }, "weight": 10
        },
        {
            "index": "ink-pen", "name": "Ink pen",
            "equipment_category": { "index": "adventuring-gear" },
            "cost": { "quantity": 2, "unit": "cp" }
        }
    ]"#;

    fn test_catalog() -> Catalog {
        Catalog::from_json(TEST_JSON).unwrap()
    }

    #[test]
    fn loads_only_armor() {
        assert_eq!(test_catalog().all_armor().count(), 3);
    }

    #[test]
    fn finds_armor_by_index() {
        let catalog = test_catalog();
        assert_eq!(catalog.armor("ring-mail").unwrap().base.name, "Ring Mail");
        assert!(catalog.armor("ink-pen").is_none());
        assert!(catalog.armor("does-not-exist").is_none());
    }

    #[test]
    fn search_is_case_insensitive_and_sorted() {
        let names: Vec<String> = test_catalog()
            .search_armor("MAIL")
            .iter()
            .map(|a| a.base.name.clone())
            .collect();
        assert_eq!(names, ["Chain Mail", "Ring Mail"]);
    }

    #[test]
    fn search_with_no_match_is_empty() {
        assert!(test_catalog().search_armor("dragon").is_empty());
    }

    #[test]
    fn real_data_loads() {
        let catalog = Catalog::load().expect("SRD data should parse");
        assert!(catalog.all_armor().count() > 0);
        for armor in catalog.all_armor() {
            assert_eq!(
                catalog.armor(&armor.base.index).unwrap().base.name,
                armor.base.name
            );
        }
    }
}
