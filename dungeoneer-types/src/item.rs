use crate::armor::ArmorStats;
use crate::general::ItemBase;
use crate::magic_items::MagicItemStats;
use crate::weapons::WeaponStats;

#[derive(Debug, Clone)]
pub struct Item {
    pub base: ItemBase,
    pub kind: ItemKind,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum ItemKind {
    Armor(ArmorStats),
    Weapon(WeaponStats),
    Magic(MagicItemStats),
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

    pub fn magic(&self) -> Option<&MagicItemStats> {
        match &self.kind {
            ItemKind::Magic(m) => Some(m),
            _ => None,
        }
    }

    pub fn is_equippable(&self) -> bool {
        match &self.kind {
            ItemKind::Armor(_) | ItemKind::Weapon(_) => true,
            // Potions, scrolls and ammunition are used up, not worn.
            ItemKind::Magic(m) => !matches!(
                m.equipment_category.index.as_str(),
                "potion" | "scroll" | "ammunition"
            ),
            ItemKind::Other => false,
        }
    }
}
