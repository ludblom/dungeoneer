use serde::{Deserialize, Serialize};

use crate::character::ability::{abilities_from_refs, Ability};
use crate::character::skill::Skill;
use crate::srd::ApiRef;
use crate::srd::Choice;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Class {
    pub index: String,
    pub name: String,
    pub hit_die: u32,
    #[serde(deserialize_with = "abilities_from_refs")]
    pub saving_throws: Vec<Ability>,
    pub proficiencies: Vec<ApiRef>,
    pub proficiency_choices: Vec<Choice<ProficiencyOption>>,
    #[serde(default)]
    pub multi_classing: MultiClassing,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MultiClassing {
    #[serde(default)]
    pub proficiencies: Vec<ApiRef>,
    #[serde(default)]
    pub proficiency_choices: Vec<Choice<ProficiencyOption>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Subclass {
    pub index: String,
    pub name: String,
    pub class: ApiRef,
    pub subclass_flavor: String,
    pub desc: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ClassLevel {
    pub index: String,
    pub level: u32,
    pub class: ApiRef,
    #[serde(default)]
    pub subclass: Option<ApiRef>,
    pub features: Vec<ApiRef>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "option_type", rename_all = "lowercase")]
pub enum ProficiencyOption {
    Reference { item: ApiRef },
    Choice { choice: Choice<ProficiencyOption> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ClassSelection {
    pub class: String,
    pub subclass: Option<String>,
    pub level: u32,
    pub skill_choices: Vec<Skill>,
    #[serde(default)]
    pub ability_score_improvements: Vec<[Ability; 2]>,
    #[serde(default)]
    pub hit_point_rolls: Vec<u32>,
}
