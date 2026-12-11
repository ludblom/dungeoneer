use std::fmt;

use dungeoneer_types::character::inventory::{Inventory, InventoryEntry};
use dungeoneer_types::equipment::armor::{ArmorCategory, ArmorStats};
use dungeoneer_types::equipment::item::{Item, ItemKind};
use dungeoneer_types::equipment::weapons::BaseWeapon;

use crate::catalog::ItemCatalog;
use crate::equipment::weapons::{base_weapon, base_weapon_choices};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryError {
    UnknownItem(String),
    NotInInventory(String),
    NotEquippable(String),
    NoAttunement(String),
    TooManyAttuned,
    NoBaseItemChoice(String),
    InvalidBaseItem { item: String, base: String },
    ZeroQuantity,
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InventoryError::UnknownItem(item) => write!(f, "unknown item '{item}'"),
            InventoryError::NotInInventory(item) => write!(f, "'{item}' is not in the inventory"),
            InventoryError::NotEquippable(item) => write!(f, "'{item}' can't be equipped"),
            InventoryError::NoAttunement(item) => write!(f, "'{item}' doesn't require attunement"),
            InventoryError::NoBaseItemChoice(item) => {
                write!(f, "'{item}' has no base weapon to choose")
            }
            InventoryError::InvalidBaseItem { item, base } => {
                write!(f, "'{base}' can't be the base weapon of '{item}'")
            }
            InventoryError::TooManyAttuned => {
                write!(f, "already attuned to {MAX_ATTUNED} items")
            }
            InventoryError::ZeroQuantity => write!(f, "quantity must be at least 1"),
        }
    }
}

impl std::error::Error for InventoryError {}

pub const MAX_ATTUNED: usize = 3;

pub fn requires_attunement(item: &Item) -> bool {
    item.magic().is_some_and(|m| m.requires_attunement)
}

pub fn attuned_items(inventory: &Inventory) -> Vec<&InventoryEntry> {
    inventory.entries.iter().filter(|e| e.attuned).collect()
}

pub fn is_active(entry: &InventoryEntry, items: &ItemCatalog) -> bool {
    let Some(item) = items.get(&entry.item) else {
        return false;
    };
    entry.equipped && (entry.attuned || !requires_attunement(item))
}

pub fn set_attuned(
    inventory: &mut Inventory,
    items: &ItemCatalog,
    index: &str,
    attuned: bool,
) -> Result<(), InventoryError> {
    let entry = inventory
        .get(index)
        .ok_or_else(|| InventoryError::NotInInventory(index.to_string()))?;
    let item = items
        .get(index)
        .ok_or_else(|| InventoryError::UnknownItem(index.to_string()))?;
    if attuned && !entry.attuned {
        if !requires_attunement(item) {
            return Err(InventoryError::NoAttunement(index.to_string()));
        }
        if attuned_items(inventory).len() >= MAX_ATTUNED {
            return Err(InventoryError::TooManyAttuned);
        }
    }
    if let Some(entry) = inventory.get_mut(index) {
        entry.attuned = attuned;
    }
    Ok(())
}

pub fn set_base_item(
    inventory: &mut Inventory,
    items: &ItemCatalog,
    index: &str,
    base: &str,
) -> Result<(), InventoryError> {
    if inventory.get(index).is_none() {
        return Err(InventoryError::NotInInventory(index.to_string()));
    }
    let item = items
        .get(index)
        .ok_or_else(|| InventoryError::UnknownItem(index.to_string()))?;
    match base_weapon(item) {
        None | Some(BaseWeapon::Fixed(_)) => {
            return Err(InventoryError::NoBaseItemChoice(index.to_string()));
        }
        Some(_) => {}
    }
    if !base_weapon_choices(item, items)
        .iter()
        .any(|choice| choice.base.index == base)
    {
        return Err(InventoryError::InvalidBaseItem {
            item: index.to_string(),
            base: base.to_string(),
        });
    }
    if let Some(entry) = inventory.get_mut(index) {
        entry.base_item = Some(base.to_string());
    }
    Ok(())
}

pub fn is_equippable(item: &Item) -> bool {
    match &item.kind {
        ItemKind::Armor(_) | ItemKind::Weapon(_) => true,
        ItemKind::Magic(m) => !matches!(
            m.equipment_category.index.as_str(),
            "potion" | "scroll" | "ammunition"
        ),
        ItemKind::Other => false,
    }
}

pub fn add_item(
    inventory: &mut Inventory,
    items: &ItemCatalog,
    index: &str,
    quantity: u32,
) -> Result<(), InventoryError> {
    if quantity == 0 {
        return Err(InventoryError::ZeroQuantity);
    }
    if items.get(index).is_none() {
        return Err(InventoryError::UnknownItem(index.to_string()));
    }
    match inventory.get_mut(index) {
        Some(entry) => entry.quantity += quantity,
        None => inventory.entries.push(InventoryEntry {
            item: index.to_string(),
            quantity,
            equipped: false,
            attuned: false,
            base_item: None,
        }),
    }
    Ok(())
}

pub fn remove_item(
    inventory: &mut Inventory,
    index: &str,
    quantity: u32,
) -> Result<(), InventoryError> {
    if quantity == 0 {
        return Err(InventoryError::ZeroQuantity);
    }
    let entry = inventory
        .get_mut(index)
        .ok_or_else(|| InventoryError::NotInInventory(index.to_string()))?;
    entry.quantity = entry.quantity.saturating_sub(quantity);
    if entry.quantity == 0 {
        inventory.entries.retain(|e| e.item != index);
    }
    Ok(())
}

pub fn set_equipped(
    inventory: &mut Inventory,
    items: &ItemCatalog,
    index: &str,
    equipped: bool,
) -> Result<(), InventoryError> {
    if inventory.get(index).is_none() {
        return Err(InventoryError::NotInInventory(index.to_string()));
    }
    let item = items
        .get(index)
        .ok_or_else(|| InventoryError::UnknownItem(index.to_string()))?;

    if equipped {
        if !is_equippable(item) {
            return Err(InventoryError::NotEquippable(index.to_string()));
        }
        if let Some(slot) = armor_slot(item) {
            for entry in inventory.entries.iter_mut() {
                let same_slot = items.get(&entry.item).and_then(armor_slot) == Some(slot);
                if entry.item != index && same_slot {
                    entry.equipped = false;
                }
            }
        }
    }

    if let Some(entry) = inventory.get_mut(index) {
        entry.equipped = equipped;
    }
    Ok(())
}

pub fn total_weight(inventory: &Inventory, items: &ItemCatalog) -> f32 {
    inventory
        .entries
        .iter()
        .map(|e| {
            let weight = items
                .get(&e.item)
                .and_then(|i| i.base.weight)
                .unwrap_or(0.0);
            weight * e.quantity as f32
        })
        .sum()
}

pub fn equipped_armor<'a>(
    inventory: &Inventory,
    items: &'a ItemCatalog,
) -> (Option<&'a ArmorStats>, Option<&'a ArmorStats>) {
    let mut body = None;
    let mut shield = None;
    for entry in inventory.entries.iter().filter(|e| e.equipped) {
        let Some(item) = items.get(&entry.item) else {
            continue;
        };
        match armor_slot(item) {
            Some(ArmorSlot::Body) => body = item.armor(),
            Some(ArmorSlot::Shield) => shield = item.armor(),
            None => {}
        }
    }
    (body, shield)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArmorSlot {
    Body,
    Shield,
}

fn armor_slot(item: &Item) -> Option<ArmorSlot> {
    item.armor().map(|a| match a.armor_category {
        ArmorCategory::Shield => ArmorSlot::Shield,
        _ => ArmorSlot::Body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> ItemCatalog {
        ItemCatalog::load().unwrap()
    }

    #[test]
    fn attune_only_items_that_require_it() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "cloak-of-protection", 1).unwrap();
        add_item(&mut inv, &items, "dagger", 1).unwrap();
        set_attuned(&mut inv, &items, "cloak-of-protection", true).unwrap();
        assert!(inv.get("cloak-of-protection").unwrap().attuned);
        assert_eq!(
            set_attuned(&mut inv, &items, "dagger", true),
            Err(InventoryError::NoAttunement("dagger".to_string()))
        );
        assert_eq!(
            set_attuned(&mut inv, &items, "ring-of-protection", true),
            Err(InventoryError::NotInInventory(
                "ring-of-protection".to_string()
            ))
        );
        set_attuned(&mut inv, &items, "cloak-of-protection", false).unwrap();
        assert!(attuned_items(&inv).is_empty());
    }

    #[test]
    fn at_most_three_attuned() {
        let items = catalog();
        let mut inv = Inventory::default();
        let magic = [
            "cloak-of-protection",
            "ring-of-protection",
            "bracers-of-defense",
            "staff-of-fire",
        ];
        for index in magic {
            add_item(&mut inv, &items, index, 1).unwrap();
        }
        for index in &magic[..3] {
            set_attuned(&mut inv, &items, index, true).unwrap();
        }
        assert_eq!(
            set_attuned(&mut inv, &items, "staff-of-fire", true),
            Err(InventoryError::TooManyAttuned)
        );
        set_attuned(&mut inv, &items, "cloak-of-protection", true).unwrap();
        set_attuned(&mut inv, &items, "cloak-of-protection", false).unwrap();
        set_attuned(&mut inv, &items, "staff-of-fire", true).unwrap();
        assert_eq!(attuned_items(&inv).len(), 3);
    }

    #[test]
    fn active_needs_equipped_and_attuned() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "cloak-of-protection", 1).unwrap();
        add_item(&mut inv, &items, "chain-mail", 1).unwrap();
        let active = |inv: &Inventory, index: &str| is_active(inv.get(index).unwrap(), &items);
        assert!(!active(&inv, "cloak-of-protection"));
        set_equipped(&mut inv, &items, "cloak-of-protection", true).unwrap();
        assert!(!active(&inv, "cloak-of-protection"));
        set_attuned(&mut inv, &items, "cloak-of-protection", true).unwrap();
        assert!(active(&inv, "cloak-of-protection"));
        set_equipped(&mut inv, &items, "cloak-of-protection", false).unwrap();
        assert!(!active(&inv, "cloak-of-protection"));
        assert!(!active(&inv, "chain-mail"));
        set_equipped(&mut inv, &items, "chain-mail", true).unwrap();
        assert!(active(&inv, "chain-mail"));
    }

    #[test]
    fn add_new_and_existing_items() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "torch", 2).unwrap();
        add_item(&mut inv, &items, "torch", 3).unwrap();
        add_item(&mut inv, &items, "dagger", 1).unwrap();
        assert_eq!(inv.entries.len(), 2);
        assert_eq!(inv.get("torch").unwrap().quantity, 5);
    }

    #[test]
    fn add_rejects_unknown_items_and_zero() {
        let items = catalog();
        let mut inv = Inventory::default();
        assert_eq!(
            add_item(&mut inv, &items, "lightsaber", 1),
            Err(InventoryError::UnknownItem("lightsaber".to_string()))
        );
        assert_eq!(
            add_item(&mut inv, &items, "torch", 0),
            Err(InventoryError::ZeroQuantity)
        );
        assert!(inv.entries.is_empty());
    }

    #[test]
    fn remove_decreases_and_deletes() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "torch", 3).unwrap();
        remove_item(&mut inv, "torch", 1).unwrap();
        assert_eq!(inv.get("torch").unwrap().quantity, 2);
        remove_item(&mut inv, "torch", 5).unwrap();
        assert!(inv.get("torch").is_none());
        assert_eq!(
            remove_item(&mut inv, "torch", 1),
            Err(InventoryError::NotInInventory("torch".to_string()))
        );
    }

    #[test]
    fn equip_and_unequip() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "longsword", 1).unwrap();
        set_equipped(&mut inv, &items, "longsword", true).unwrap();
        assert!(inv.get("longsword").unwrap().equipped);
        set_equipped(&mut inv, &items, "longsword", false).unwrap();
        assert!(!inv.get("longsword").unwrap().equipped);
    }

    #[test]
    fn cannot_equip_potions_or_gear() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "potion-of-healing-common", 1).unwrap();
        add_item(&mut inv, &items, "torch", 1).unwrap();
        assert_eq!(
            set_equipped(&mut inv, &items, "potion-of-healing-common", true),
            Err(InventoryError::NotEquippable(
                "potion-of-healing-common".to_string()
            ))
        );
        assert_eq!(
            set_equipped(&mut inv, &items, "torch", true),
            Err(InventoryError::NotEquippable("torch".to_string()))
        );
        assert_eq!(
            set_equipped(&mut inv, &items, "dagger", true),
            Err(InventoryError::NotInInventory("dagger".to_string()))
        );
    }

    #[test]
    fn only_one_body_armor_and_one_shield() {
        let items = catalog();
        let mut inv = Inventory::default();
        for index in ["chain-mail", "leather-armor", "shield"] {
            add_item(&mut inv, &items, index, 1).unwrap();
        }
        set_equipped(&mut inv, &items, "chain-mail", true).unwrap();
        set_equipped(&mut inv, &items, "shield", true).unwrap();
        set_equipped(&mut inv, &items, "leather-armor", true).unwrap();

        assert!(!inv.get("chain-mail").unwrap().equipped);
        assert!(inv.get("leather-armor").unwrap().equipped);
        // The shield is a different slot, so it stays equipped.
        assert!(inv.get("shield").unwrap().equipped);
    }

    #[test]
    fn total_weight_counts_quantity() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "chain-mail", 1).unwrap(); // 55 lb
        add_item(&mut inv, &items, "torch", 3).unwrap(); // 1 lb each
        add_item(&mut inv, &items, "potion-of-healing-common", 2).unwrap(); // no weight
        assert_eq!(total_weight(&inv, &items), 58.0);
    }

    #[test]
    fn equipped_armor_only_counts_equipped() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "chain-mail", 1).unwrap();
        add_item(&mut inv, &items, "shield", 1).unwrap();
        assert!(equipped_armor(&inv, &items).0.is_none());

        set_equipped(&mut inv, &items, "chain-mail", true).unwrap();
        set_equipped(&mut inv, &items, "shield", true).unwrap();
        let (body, shield) = equipped_armor(&inv, &items);
        assert_eq!(body.unwrap().armor_class.base, 16);
        assert_eq!(shield.unwrap().armor_class.base, 2);
    }

    #[test]
    fn choosing_a_base_weapon() {
        let items = catalog();
        let mut inv = Inventory::default();
        add_item(&mut inv, &items, "weapon-1", 1).unwrap();
        add_item(&mut inv, &items, "flame-tongue", 1).unwrap();
        add_item(&mut inv, &items, "staff-of-fire", 1).unwrap();
        add_item(&mut inv, &items, "longsword", 1).unwrap();

        set_base_item(&mut inv, &items, "weapon-1", "longsword").unwrap();
        assert_eq!(
            inv.get("weapon-1").unwrap().base_item.as_deref(),
            Some("longsword")
        );
        assert_eq!(
            set_base_item(&mut inv, &items, "flame-tongue", "dagger"),
            Err(InventoryError::InvalidBaseItem {
                item: "flame-tongue".to_string(),
                base: "dagger".to_string()
            })
        );
        for index in ["staff-of-fire", "longsword"] {
            assert_eq!(
                set_base_item(&mut inv, &items, index, "dagger"),
                Err(InventoryError::NoBaseItemChoice(index.to_string()))
            );
        }
        assert_eq!(
            set_base_item(&mut inv, &items, "dagger-of-venom", "dagger"),
            Err(InventoryError::NotInInventory(
                "dagger-of-venom".to_string()
            ))
        );
    }
}
