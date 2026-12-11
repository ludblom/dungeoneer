use serde::{Deserialize, Serialize};

use crate::character::skill::Skill;
use crate::srd::ApiRef;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Background {
    pub index: String,
    pub name: String,
    pub starting_proficiencies: Vec<ApiRef>,
    pub feature: BackgroundFeature,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct BackgroundFeature {
    pub name: String,
    #[serde(default)]
    pub desc: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum BackgroundSelection {
    Srd(String),
    Custom(CustomBackground),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct CustomBackground {
    pub name: String,
    #[serde(default)]
    pub skills: Vec<Skill>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<BackgroundFeature>,
}
