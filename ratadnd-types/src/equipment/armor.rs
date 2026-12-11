use serde::{Deserialize, Serialize};

use crate::character::ability::Ability;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum ArmorCategory {
    Light,
    Medium,
    Heavy,
    Shield,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct ArmorClass {
    pub base: u8,
    pub dex_bonus: bool,
    #[serde(default)]
    pub max_bonus: Option<u8>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ArmorStats {
    pub armor_category: ArmorCategory,
    pub armor_class: ArmorClass,
    pub str_minimum: u8,
    pub stealth_disadvantage: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnarmoredDefense {
    pub base: i64,
    pub extra_ability: Option<Ability>,
    pub allows_shield: bool,
}
