use serde::{Deserialize, Serialize};

use crate::character::ability::Ability;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ExpendedSlots {
    #[serde(default)]
    pub spell_slots: [u32; 9],
    #[serde(default)]
    pub pact_slots: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpellChoices {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cantrips: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spellbook: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prepared: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SpellOrigin {
    Race(String),
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct SpellGrant {
    pub origin: SpellOrigin,
    pub ability: Ability,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
}
