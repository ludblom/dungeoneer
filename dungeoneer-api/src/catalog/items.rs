use std::collections::HashMap;

use serde::Deserialize;

use dungeoneer_types::equipment::item::ItemBase;
use dungeoneer_types::equipment::item::{Item, ItemKind};
use dungeoneer_types::equipment::magic_items::MagicItemStats;

const EQUIPMENT_JSON: &str = include_str!("../../data/5e-SRD-Equipment.json");
const MAGIC_ITEMS_JSON: &str = include_str!("../../data/5e-SRD-Magic-Items.json");

pub struct ItemCatalog {
    items: HashMap<String, Item>,
}

impl ItemCatalog {
    pub fn load() -> Result<ItemCatalog, serde_json::Error> {
        ItemCatalog::from_json(EQUIPMENT_JSON, MAGIC_ITEMS_JSON)
    }

    pub fn from_json(
        equipment_json: &str,
        magic_items_json: &str,
    ) -> Result<ItemCatalog, serde_json::Error> {
        let mut items = HashMap::new();

        let equipment: Vec<serde_json::Value> = serde_json::from_str(equipment_json)?;
        for value in equipment {
            let base = ItemBase::deserialize(&value)?;
            let kind = match value["equipment_category"]["index"].as_str() {
                Some("armor") => ItemKind::Armor(serde_json::from_value(value)?),
                Some("weapon") => ItemKind::Weapon(serde_json::from_value(value)?),
                _ => ItemKind::Other,
            };
            items.insert(base.index.clone(), Item { base, kind });
        }

        let magic_items: Vec<serde_json::Value> = serde_json::from_str(magic_items_json)?;
        for value in magic_items {
            let base = ItemBase::deserialize(&value)?;
            let mut stats: MagicItemStats = serde_json::from_value(value)?;
            stats.requires_attunement = base
                .desc
                .first()
                .is_some_and(|line| line.contains("requires attunement"));
            items.insert(
                base.index.clone(),
                Item {
                    base,
                    kind: ItemKind::Magic(stats),
                },
            );
        }

        Ok(ItemCatalog { items })
    }

    pub fn get(&self, index: &str) -> Option<&Item> {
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
    use crate::character::inventory::is_equippable;
    use dungeoneer_types::equipment::magic_items::RarityLevel;
    use dungeoneer_types::equipment::weapons::WeaponCategory;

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

    const TEST_JSON_MAGIC_ITEMS: &str = r#"[
        {
            "index": "potion-of-healing", "name": "Potion of Healing",
            "equipment_category": { "index": "potion", "name": "Potion" },
            "rarity": { "name": "Varies" },
            "variant": false,
            "variants": [
                { "index": "potion-of-healing-greater", "name": "Potion of Greater Healing" }
            ],
            "desc": ["Potion, rarity varies", "You regain hit points when you drink this potion."]
        },
        {
            "index": "potion-of-healing-greater", "name": "Potion of Greater Healing",
            "equipment_category": { "index": "potion", "name": "Potion" },
            "rarity": { "name": "Uncommon" },
            "variant": true, "variants": [],
            "desc": ["Potion, uncommon", "You regain 4d4 + 4 hit points when you drink this potion."]
        },
        {
            "index": "ring-of-protection", "name": "Ring of Protection",
            "equipment_category": { "index": "ring", "name": "Ring" },
            "rarity": { "name": "Rare" },
            "variant": false, "variants": [],
            "desc": ["Ring, rare (requires attunement)", "You gain a +1 bonus to AC and saving throws."]
        },
        {
            "index": "flame-tongue", "name": "Flame Tongue",
            "equipment_category": { "index": "weapon", "name": "Weapon" },
            "rarity": { "name": "Rare" },
            "variant": false, "variants": [],
            "desc": ["Weapon (any sword), rare (requires attunement)", "Flames burst from the blade."]
        }
    ]"#;

    fn test_catalog() -> ItemCatalog {
        ItemCatalog::from_json(TEST_JSON_EQUIPMENT, TEST_JSON_MAGIC_ITEMS).unwrap()
    }

    #[test]
    fn loads_every_item() {
        assert_eq!(test_catalog().all().count(), 11);
    }

    #[test]
    fn items_get_the_right_kind() {
        let catalog = test_catalog();
        assert!(matches!(
            catalog.get("ring-mail").unwrap().kind,
            ItemKind::Armor(_)
        ));
        assert!(matches!(
            catalog.get("dagger").unwrap().kind,
            ItemKind::Weapon(_)
        ));
        assert!(matches!(
            catalog.get("ink-pen").unwrap().kind,
            ItemKind::Other
        ));
    }

    #[test]
    fn finds_item_by_index() {
        let catalog = test_catalog();
        assert_eq!(catalog.get("ink-pen").unwrap().base.name, "Ink pen");
        assert!(catalog.get("does-not-exist").is_none());
    }

    #[test]
    fn armor_and_weapon_helpers() {
        let catalog = test_catalog();

        let ring_mail = catalog.get("ring-mail").unwrap();
        assert_eq!(ring_mail.armor().unwrap().armor_class.base, 14);
        assert!(ring_mail.weapon().is_none());
        assert!(is_equippable(ring_mail));

        let ink_pen = catalog.get("ink-pen").unwrap();
        assert!(ink_pen.armor().is_none());
        assert!(ink_pen.weapon().is_none());
        assert!(!is_equippable(ink_pen));
    }

    #[test]
    fn weapon_fields() {
        let catalog = test_catalog();

        let dagger = catalog.get("dagger").unwrap().weapon().unwrap();
        assert_eq!(dagger.weapon_category, WeaponCategory::Simple);
        assert_eq!(dagger.damage.as_ref().unwrap().damage_dice, "1d4");
        assert_eq!(dagger.throw_range.unwrap().long, Some(60));
        assert!(dagger.has_property("finesse"));
        assert!(!dagger.has_property("heavy"));

        let longsword = catalog.get("longsword").unwrap().weapon().unwrap();
        assert_eq!(
            longsword.two_handed_damage.as_ref().unwrap().damage_dice,
            "1d10"
        );
        assert!(longsword.throw_range.is_none());

        let net = catalog.get("net").unwrap().weapon().unwrap();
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
            [
                "Chain Mail",
                "Flame Tongue",
                "Ink pen",
                "Longsword",
                "Net",
                "Potion of Greater Healing",
                "Potion of Healing",
                "Ring Mail",
                "Ring of Protection"
            ]
        );
    }

    #[test]
    fn search_with_no_match_is_empty() {
        assert!(test_catalog().search("lightsaber").is_empty());
    }

    #[test]
    fn magic_items_get_magic_kind() {
        let catalog = test_catalog();
        let ring = catalog.get("ring-of-protection").unwrap();
        let stats = ring.magic().unwrap();
        assert_eq!(stats.rarity.name, RarityLevel::Rare);
        assert!(stats.requires_attunement);
        assert!(ring.base.cost.is_none());
        assert!(is_equippable(ring));

        // A magic weapon is Magic, not Weapon: it has no damage stats of its own.
        let flame_tongue = catalog.get("flame-tongue").unwrap();
        assert!(flame_tongue.magic().is_some());
        assert!(flame_tongue.weapon().is_none());
    }

    #[test]
    fn potions_are_not_equippable() {
        let potion = test_catalog()
            .get("potion-of-healing-greater")
            .unwrap()
            .clone();
        assert!(!is_equippable(&potion));
        assert!(!potion.magic().unwrap().requires_attunement);
    }

    #[test]
    fn magic_item_variants() {
        let catalog = test_catalog();
        let parent = catalog.get("potion-of-healing").unwrap().magic().unwrap();
        assert_eq!(parent.rarity.name, RarityLevel::Varies);
        assert!(!parent.variant);
        assert_eq!(parent.variants[0].index, "potion-of-healing-greater");

        let child = catalog
            .get("potion-of-healing-greater")
            .unwrap()
            .magic()
            .unwrap();
        assert!(child.variant);
        assert_eq!(child.rarity.name, RarityLevel::Uncommon);
    }

    #[test]
    fn real_data_loads() {
        let catalog = ItemCatalog::load().expect("SRD data should parse");
        assert!(catalog.all().count() > 0);
        assert!(catalog.all().any(|i| i.armor().is_some()));
        assert!(catalog.all().any(|i| i.weapon().is_some()));
        assert!(catalog.all().any(|i| i.magic().is_some()));
        for item in catalog.all() {
            assert_eq!(
                catalog.get(&item.base.index).unwrap().base.name,
                item.base.name
            );
        }
    }
}
