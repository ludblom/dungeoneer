use std::collections::HashMap;

use serde::Deserialize;

use crate::general::ItemBase;
use crate::item::{Item, ItemKind};

const EQUIPMENT_JSON: &str = include_str!("../../data/5e-SRD-Equipment.json");

pub struct EquipmentCatalog {
    items: HashMap<String, Item>,
}

impl EquipmentCatalog {
    pub fn load() -> Result<EquipmentCatalog, serde_json::Error> {
        EquipmentCatalog::from_json(EQUIPMENT_JSON)
    }

    pub fn from_json(json: &str) -> Result<EquipmentCatalog, serde_json::Error> {
        let values: Vec<serde_json::Value> = serde_json::from_str(json)?;

        let mut items = HashMap::new();
        for value in values {
            let base = ItemBase::deserialize(&value)?;
            let kind = match value["equipment_category"]["index"].as_str() {
                Some("armor") => ItemKind::Armor(serde_json::from_value(value)?),
                Some("weapon") => ItemKind::Weapon(serde_json::from_value(value)?),
                _ => ItemKind::Other,
            };
            items.insert(base.index.clone(), Item { base, kind });
        }

        Ok(EquipmentCatalog { items })
    }

    pub fn item(&self, index: &str) -> Option<&Item> {
        self.items.get(index)
    }

    pub fn all(&self) -> impl Iterator<Item = &Item> {
        self.items.values()
    }

    pub fn search(&self, query: &str) -> Vec<&Item> {
        let query = query.to_lowercase();
        let mut found: Vec<&Item> = self
            .all()
            .filter(|i| i.base.name.to_lowercase().contains(&query))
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

    #[test]
    fn loads_every_item() {
        assert_eq!(test_catalog().all().count(), 7);
    }

    #[test]
    fn items_get_the_right_kind() {
        let catalog = test_catalog();
        assert!(matches!(
            catalog.item("ring-mail").unwrap().kind,
            ItemKind::Armor(_)
        ));
        assert!(matches!(
            catalog.item("dagger").unwrap().kind,
            ItemKind::Weapon(_)
        ));
        assert!(matches!(
            catalog.item("ink-pen").unwrap().kind,
            ItemKind::Other
        ));
    }

    #[test]
    fn finds_item_by_index() {
        let catalog = test_catalog();
        assert_eq!(catalog.item("ink-pen").unwrap().base.name, "Ink pen");
        assert!(catalog.item("does-not-exist").is_none());
    }

    #[test]
    fn armor_and_weapon_helpers() {
        let catalog = test_catalog();

        let ring_mail = catalog.item("ring-mail").unwrap();
        assert_eq!(ring_mail.armor().unwrap().armor_class.base, 14);
        assert!(ring_mail.weapon().is_none());
        assert!(ring_mail.is_equippable());

        let ink_pen = catalog.item("ink-pen").unwrap();
        assert!(ink_pen.armor().is_none());
        assert!(ink_pen.weapon().is_none());
        assert!(!ink_pen.is_equippable());
    }

    #[test]
    fn weapon_fields() {
        let catalog = test_catalog();

        let dagger = catalog.item("dagger").unwrap().weapon().unwrap();
        assert_eq!(dagger.weapon_category, WeaponCategory::Simple);
        assert_eq!(dagger.damage.as_ref().unwrap().damage_dice, "1d4");
        assert_eq!(dagger.throw_range.unwrap().long, Some(60));
        assert!(dagger.has_property("finesse"));
        assert!(!dagger.has_property("heavy"));

        let longsword = catalog.item("longsword").unwrap().weapon().unwrap();
        assert_eq!(
            longsword.two_handed_damage.as_ref().unwrap().damage_dice,
            "1d10"
        );
        assert!(longsword.throw_range.is_none());

        let net = catalog.item("net").unwrap().weapon().unwrap();
        assert!(net.damage.is_none());
        assert!(net.properties.is_empty());
        assert_eq!(net.special.len(), 1);
    }

    #[test]
    fn search_covers_all_kinds() {
        let names: Vec<String> = test_catalog()
            .search("N")
            .iter()
            .map(|i| i.base.name.clone())
            .collect();
        assert_eq!(
            names,
            ["Chain Mail", "Ink pen", "Longsword", "Net", "Ring Mail"]
        );
    }

    #[test]
    fn search_with_no_match_is_empty() {
        assert!(test_catalog().search("lightsaber").is_empty());
    }

    #[test]
    fn real_data_loads() {
        let catalog = EquipmentCatalog::load().expect("SRD data should parse");
        assert!(catalog.all().count() > 0);
        assert!(catalog.all().any(|i| i.armor().is_some()));
        assert!(catalog.all().any(|i| i.weapon().is_some()));
        for item in catalog.all() {
            assert_eq!(
                catalog.item(&item.base.index).unwrap().base.name,
                item.base.name
            );
        }
    }
}
