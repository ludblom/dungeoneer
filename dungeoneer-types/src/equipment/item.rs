use serde::{Deserialize, Serialize};

use crate::character::money::CoinUnit;
use crate::equipment::armor::ArmorStats;
use crate::equipment::magic_items::MagicItemStats;
use crate::equipment::weapons::WeaponStats;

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
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ItemBase {
    pub index: String,
    pub name: String,
    #[serde(default)]
    pub cost: Option<Cost>,
    #[serde(default)]
    pub weight: Option<f32>,
    #[serde(default)]
    pub desc: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Cost {
    pub quantity: i64,
    pub unit: CoinUnit,
}
