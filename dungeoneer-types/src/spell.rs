use serde::{Deserialize, Serialize};

use crate::character::ability::{ability_from_ref, Ability};
use crate::srd::ApiRef;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Spell {
    pub index: String,
    pub name: String,
    pub level: u32,
    pub school: ApiRef,
    pub casting_time: String,
    pub range: String,
    pub duration: String,
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub ritual: bool,
    #[serde(default)]
    pub concentration: bool,
    #[serde(default)]
    pub desc: Vec<String>,
    #[serde(default)]
    pub higher_level: Vec<String>,
    #[serde(default)]
    pub classes: Vec<ApiRef>,
    #[serde(default)]
    pub subclasses: Vec<ApiRef>,
    #[serde(default)]
    pub attack_type: Option<String>,
    #[serde(default)]
    pub dc: Option<SpellSave>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SpellSave {
    #[serde(rename = "dc_type", deserialize_with = "ability_from_ref")]
    pub ability: Ability,
}

impl Spell {
    pub fn is_cantrip(&self) -> bool {
        self.level == 0
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.classes.iter().any(|c| c.index == class)
    }

    pub fn has_subclass(&self, subclass: &str) -> bool {
        self.subclasses.iter().any(|s| s.index == subclass)
    }
}
