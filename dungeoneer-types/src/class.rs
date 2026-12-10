use serde::{Deserialize, Serialize};

use crate::ability::{abilities_from_refs, Ability};
use crate::choice::Choice;
use crate::general::ApiRef;
use crate::skill::Skill;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Class {
    pub index: String,
    pub name: String,
    pub hit_die: u32,
    #[serde(deserialize_with = "abilities_from_refs")]
    pub saving_throws: Vec<Ability>,
    pub proficiencies: Vec<ApiRef>,
    pub proficiency_choices: Vec<Choice<ProficiencyOption>>,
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
    pub level: u32,
    pub skill_choices: Vec<Skill>,
}
