use serde::{Deserialize, Serialize};

use crate::character::ability::{Ability, AbilityBonus};
use crate::srd::ApiRef;
use crate::srd::{Choice, ReferenceOption};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Race {
    pub index: String,
    pub name: String,
    pub speed: u32,
    pub size: Size,
    pub ability_bonuses: Vec<AbilityBonus>,
    #[serde(default)]
    pub ability_bonus_options: Option<Choice<AbilityBonus>>,
    pub languages: Vec<ApiRef>,
    #[serde(default)]
    pub language_options: Option<Choice<ReferenceOption>>,
    pub traits: Vec<ApiRef>,
    pub subraces: Vec<ApiRef>,
    pub age: String,
    pub alignment: String,
    pub size_description: String,
    pub language_desc: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Size {
    Small,
    Medium,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Subrace {
    pub index: String,
    pub name: String,
    pub race: ApiRef,
    pub desc: String,
    pub ability_bonuses: Vec<AbilityBonus>,
    pub racial_traits: Vec<ApiRef>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Trait {
    pub index: String,
    pub name: String,
    pub desc: Vec<String>,
    #[serde(default)]
    pub races: Vec<ApiRef>,
    #[serde(default)]
    pub subraces: Vec<ApiRef>,
    #[serde(default)]
    pub proficiencies: Vec<ApiRef>,
    #[serde(default)]
    pub proficiency_choices: Option<Choice<ReferenceOption>>,
    #[serde(default)]
    pub language_options: Option<Choice<ReferenceOption>>,
    #[serde(default)]
    pub parent: Option<ApiRef>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct RaceSelection {
    pub race: String,
    #[serde(default)]
    pub subrace: Option<String>,
    #[serde(default)]
    pub ability_bonus_choices: Vec<Ability>,
    #[serde(default)]
    pub language_choices: Vec<String>,
    #[serde(default)]
    pub proficiency_choices: Vec<String>,
}
