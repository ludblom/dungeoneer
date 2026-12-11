use serde::{Deserialize, Serialize};

use crate::character::ability::Ability;
use crate::spell::Spell;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spellcaster {
    pub class: String,
    pub name: String,
    pub ability: Ability,
    pub attack_bonus: i64,
    pub save_dc: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpellSlots {
    pub spell_slots: [u32; 9],
    pub pact: Option<PactSlots>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PactSlots {
    pub count: u32,
    pub level: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    Spell(u32),
    Pact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preparation {
    Known,
    Prepared,
    Spellbook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellList {
    Cantrips,
    Known,
    Spellbook,
    Prepared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellLimits {
    pub preparation: Preparation,
    pub max_level: u32,
    pub cantrips: u32,
    pub known: Option<u32>,
    pub prepared: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellSource {
    Cantrip,
    Known,
    Spellbook,
    Prepared,
    AlwaysPrepared,
    Granted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpellFrom {
    Class(String),
    Grant(SpellOrigin),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellHit {
    Attack(i64),
    Save { ability: Ability, dc: i64 },
}

#[derive(Debug, Clone)]
pub struct CharacterSpell<'a> {
    pub spell: &'a Spell,
    pub from: SpellFrom,
    pub source: SpellSource,
    pub castable: bool,
    pub ability: Ability,
    pub hit: Option<SpellHit>,
}
