use serde::{Deserialize, Serialize};

use crate::srd::ApiRef;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WeaponStats {
    pub weapon_category: WeaponCategory,
    pub weapon_range: WeaponRange,
    #[serde(default)]
    pub damage: Option<Damage>,
    #[serde(default)]
    pub two_handed_damage: Option<Damage>,
    pub range: Range,
    #[serde(default)]
    pub throw_range: Option<Range>,
    #[serde(default)]
    pub properties: Vec<ApiRef>,
    #[serde(default)]
    pub special: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WeaponCategory {
    Simple,
    Martial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum WeaponRange {
    Melee,
    Ranged,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Damage {
    pub damage_dice: String,
    pub damage_type: ApiRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Range {
    pub normal: u32,
    #[serde(default)]
    pub long: Option<u32>,
}

impl WeaponStats {
    pub fn has_property(&self, index: &str) -> bool {
        self.properties.iter().any(|p| p.index == index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseWeapon {
    Fixed(&'static str),
    OneOf(&'static [&'static str]),
    Any,
}
