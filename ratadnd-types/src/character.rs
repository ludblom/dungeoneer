pub mod ability;
pub mod attack;
pub mod background;
pub mod class;
pub mod defense;
pub mod hit_points;
pub mod inventory;
pub mod money;
pub mod race;
pub mod resources;
pub mod skill;
pub mod spellcasting;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::character::ability::{Ability, AbilityScores};
use crate::character::background::BackgroundSelection;
use crate::character::class::ClassSelection;
use crate::character::hit_points::HitPoints;
use crate::character::inventory::Inventory;
use crate::character::money::Wallet;
use crate::character::race::RaceSelection;
use crate::character::skill::Skill;
use crate::character::spellcasting::{ExpendedSlots, SpellGrant};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Character {
    pub name: String,
    pub race: RaceSelection,
    pub classes: Vec<ClassSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<BackgroundSelection>,
    #[serde(default)]
    pub hit_points: HitPoints,
    #[serde(default)]
    pub expended_slots: ExpendedSlots,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expended_resources: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spell_grants: Vec<SpellGrant>,
    pub base_scores: AbilityScores,
    pub inventory: Inventory,
    pub wallet: Wallet,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SaveFile {
    pub version: u32,
    pub character: Character,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Proficiencies {
    pub saving_throws: Vec<Ability>,
    pub skills: Vec<Skill>,
}
