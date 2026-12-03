use crate::armor::ArmorStats;
use crate::general::ItemBase;
use crate::weapons::WeaponStats;

/// Anything a character can carry.
#[derive(Debug, Clone)]
pub struct Item {
    pub base: ItemBase,
    pub kind: ItemKind,
}

/// The rule data an item has, if any.
// WeaponStats is much bigger than the other variants. That would matter for
// millions of values, but the catalog only holds a few hundred items.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum ItemKind {
    Armor(ArmorStats),
    Weapon(WeaponStats),
    /// Gear, tools, mounts, ... : can be carried and read, but has no rules yet.
    Other,
}

impl Item {
    pub fn armor(&self) -> Option<&ArmorStats> {
        match &self.kind {
            ItemKind::Armor(a) => Some(a),
            _ => None,
        }
    }

    pub fn weapon(&self) -> Option<&WeaponStats> {
        match &self.kind {
            ItemKind::Weapon(w) => Some(w),
            _ => None,
        }
    }

    pub fn is_equippable(&self) -> bool {
        !matches!(self.kind, ItemKind::Other)
    }
}
