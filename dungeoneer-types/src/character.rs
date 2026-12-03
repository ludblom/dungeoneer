use serde::{Deserialize, Serialize};

use crate::ability::AbilityScores;
use crate::general::Wallet;
use crate::inventory::Inventory;
use crate::race::RaceSelection;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Character {
    pub name: String,
    pub race: RaceSelection,
    pub base_scores: AbilityScores,
    pub inventory: Inventory,
    pub wallet: Wallet,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SaveFile {
    pub version: u32,
    pub character: Character,
}
