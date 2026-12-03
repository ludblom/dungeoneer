use serde::{Deserialize, Serialize};

use crate::ability::{Ability, AbilityScores};
use crate::general::Wallet;
use crate::inventory::Inventory;
use crate::race::RaceSelection;
use crate::skill::Skill;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Character {
    pub name: String,
    pub race: RaceSelection,
    #[serde(default = "first_level")]
    pub level: u32,
    pub base_scores: AbilityScores,
    pub inventory: Inventory,
    pub wallet: Wallet,
    #[serde(default)]
    pub proficiencies: Proficiencies,
}

/// Saves without a level start at level 1.
fn first_level() -> u32 {
    1
}

/// What the character is proficient in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Proficiencies {
    #[serde(default)]
    pub saving_throws: Vec<Ability>,
    #[serde(default)]
    pub skills: Vec<Skill>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SaveFile {
    pub version: u32,
    pub character: Character,
}
