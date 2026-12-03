use std::collections::HashMap;

use crate::armor::Armor;
use crate::weapons::Weapon;

const EQUIPMENT_JSON: &str = include_str!("../../data/5e-SRD-Equipment.json");

pub struct EquipmentCatalog {
    armor: HashMap<String, Armor>,
    weapons: HashMap<String, Weapon>,
}

impl EquipmentCatalog {
    pub fn load() -> Result<EquipmentCatalog, serde_json::Error> {
        EquipmentCatalog::from_json(EQUIPMENT_JSON)
    }

    pub fn from_json(json: &str) -> Result<EquipmentCatalog, serde_json::Error> {
        let items: Vec<serde_json::Value> = serde_json::from_str(json)?;

        let mut armor = HashMap::new();
        let mut weapons = HashMap::new();
        for item in items {
            match item["equipment_category"]["index"].as_str() {
                Some("armor") => {
                    let a: Armor = serde_json::from_value(item)?;
                    armor.insert(a.base.index.clone(), a);
                }
                Some("weapon") => {
                    let w: Weapon = serde_json::from_value(item)?;
                    weapons.insert(w.base.index.clone(), w);
                }
                _ => {}
            }
        }

        Ok(EquipmentCatalog { armor, weapons })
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

    pub fn weapon(&self, index: &str) -> Option<&Weapon> {
        self.weapons.get(index)
    }

    pub fn all_weapons(&self) -> impl Iterator<Item = &Weapon> {
        self.weapons.values()
    }

    pub fn search_weapons(&self, query: &str) -> Vec<&Weapon> {
        let query = query.to_lowercase();
        let mut found: Vec<&Weapon> = self
            .all_weapons()
            .filter(|w| w.base.name.to_lowercase().contains(&query))
            .collect();
        found.sort_by(|a, b| a.base.name.cmp(&b.base.name));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::WeaponCategory;

    const TEST_JSON_EQUIPMENT: &str = r#"[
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
            "index": "dagger", "name": "Dagger",
            "equipment_category": { "index": "weapon" },
            "weapon_category": "Simple", "weapon_range": "Melee",
            "cost": { "quantity": 2, "unit": "gp" }, "weight": 1,
            "damage": {
                "damage_dice": "1d4",
                "damage_type": { "index": "piercing", "name": "Piercing" }
            },
            "range": { "normal": 5 },
            "throw_range": { "normal": 20, "long": 60 },
            "properties": [
                { "index": "finesse", "name": "Finesse" },
                { "index": "light", "name": "Light" },
                { "index": "thrown", "name": "Thrown" }
            ]
        },
        {
            "index": "longsword", "name": "Longsword",
            "equipment_category": { "index": "weapon" },
            "weapon_category": "Martial", "weapon_range": "Melee",
            "cost": { "quantity": 15, "unit": "gp" }, "weight": 3,
            "damage": {
                "damage_dice": "1d8",
                "damage_type": { "index": "slashing", "name": "Slashing" }
            },
            "two_handed_damage": {
                "damage_dice": "1d10",
                "damage_type": { "index": "slashing", "name": "Slashing" }
            },
            "range": { "normal": 5 },
            "properties": [{ "index": "versatile", "name": "Versatile" }]
        },
        {
            "index": "net", "name": "Net",
            "equipment_category": { "index": "weapon" },
            "weapon_category": "Martial", "weapon_range": "Ranged",
            "cost": { "quantity": 1, "unit": "gp" }, "weight": 3,
            "range": { "normal": 5, "long": 15 },
            "special": ["A Large or smaller creature hit by a net is restrained."]
        },
        {
            "index": "ink-pen", "name": "Ink pen",
            "equipment_category": { "index": "adventuring-gear" },
            "cost": { "quantity": 2, "unit": "cp" }
        }
    ]"#;

    fn test_catalog() -> EquipmentCatalog {
        EquipmentCatalog::from_json(TEST_JSON_EQUIPMENT).unwrap()
    }

    // ---------- Armor ----------

    #[test]
    fn loads_only_armor() {
        let catalog = test_catalog();
        assert_eq!(catalog.all_armor().count(), 3);
        assert!(catalog.armor("dagger").is_none());
    }

    #[test]
    fn finds_armor_by_index() {
        let catalog = test_catalog();
        assert_eq!(catalog.armor("ring-mail").unwrap().base.name, "Ring Mail");
        assert!(catalog.armor("ink-pen").is_none());
        assert!(catalog.armor("does-not-exist").is_none());
    }

    #[test]
    fn search_armor_is_case_insensitive_and_sorted() {
        let names: Vec<String> = test_catalog()
            .search_armor("MAIL")
            .iter()
            .map(|a| a.base.name.clone())
            .collect();
        assert_eq!(names, ["Chain Mail", "Ring Mail"]);
    }

    #[test]
    fn search_armor_with_no_match_is_empty() {
        assert!(test_catalog().search_armor("dragon").is_empty());
    }

    // ---------- Weapons ----------

    #[test]
    fn loads_only_weapons() {
        let catalog = test_catalog();
        assert_eq!(catalog.all_weapons().count(), 3);
        assert!(catalog.weapon("ring-mail").is_none());
        assert!(catalog.weapon("ink-pen").is_none());
    }

    #[test]
    fn finds_weapon_by_index() {
        let catalog = test_catalog();
        let dagger = catalog.weapon("dagger").unwrap();
        assert_eq!(dagger.base.name, "Dagger");
        assert_eq!(dagger.weapon_category, WeaponCategory::Simple);
        assert_eq!(dagger.damage.as_ref().unwrap().damage_dice, "1d4");
        assert_eq!(dagger.throw_range.unwrap().long, Some(60));
        assert!(dagger.has_property("finesse"));
        assert!(!dagger.has_property("heavy"));
        assert!(catalog.weapon("does-not-exist").is_none());
    }

    #[test]
    fn optional_weapon_fields() {
        let catalog = test_catalog();

        let longsword = catalog.weapon("longsword").unwrap();
        assert_eq!(
            longsword.two_handed_damage.as_ref().unwrap().damage_dice,
            "1d10"
        );
        assert!(longsword.throw_range.is_none());

        let net = catalog.weapon("net").unwrap();
        assert!(net.damage.is_none());
        assert!(net.properties.is_empty());
        assert_eq!(net.special.len(), 1);
    }

    #[test]
    fn search_weapons_is_case_insensitive_and_sorted() {
        let names: Vec<String> = test_catalog()
            .search_weapons("N")
            .iter()
            .map(|w| w.base.name.clone())
            .collect();
        assert_eq!(names, ["Longsword", "Net"]);
    }

    #[test]
    fn search_weapons_with_no_match_is_empty() {
        assert!(test_catalog().search_weapons("lightsaber").is_empty());
    }

    // ---------- Real data ----------

    #[test]
    fn real_data_loads() {
        let catalog = EquipmentCatalog::load().expect("SRD data should parse");

        assert!(catalog.all_armor().count() > 0);
        for armor in catalog.all_armor() {
            assert_eq!(
                catalog.armor(&armor.base.index).unwrap().base.name,
                armor.base.name
            );
        }

        assert!(catalog.all_weapons().count() > 0);
        for weapon in catalog.all_weapons() {
            assert_eq!(
                catalog.weapon(&weapon.base.index).unwrap().base.name,
                weapon.base.name
            );
        }
    }
}
