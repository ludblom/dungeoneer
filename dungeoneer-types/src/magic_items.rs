use serde::{Deserialize, Serialize};

use crate::general::ApiRef;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MagicItemStats {
    pub equipment_category: ApiRef,
    pub rarity: Rarity,
    pub variant: bool,
    #[serde(default)]
    pub variants: Vec<ApiRef>,
    #[serde(skip)]
    pub requires_attunement: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct Rarity {
    pub name: RarityLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum RarityLevel {
    Common,
    Uncommon,
    Rare,
    #[serde(rename = "Very Rare")]
    VeryRare,
    Legendary,
    Artifact,
    Varies,
}
