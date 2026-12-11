use serde::{Deserialize, Serialize};

use crate::character::ability::{abilities_from_refs, ability_from_ref, Ability};
use crate::character::skill::Skill;
use crate::character::spellcasting::SpellChoices;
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
    #[serde(default)]
    pub spellcasting: Option<ClassSpellcasting>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ClassSpellcasting {
    pub level: u32,
    #[serde(deserialize_with = "ability_from_ref")]
    pub spellcasting_ability: Ability,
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
    #[serde(default)]
    pub spellcasting: Option<LevelSpellcasting>,
    #[serde(default)]
    pub class_specific: Option<ClassSpecific>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ClassSpecific {
    #[serde(default)]
    pub rage_count: Option<u32>,
    #[serde(default)]
    pub rage_damage_bonus: Option<i64>,
    #[serde(default)]
    pub bardic_inspiration_die: Option<u32>,
    #[serde(default)]
    pub channel_divinity_charges: Option<u32>,
    #[serde(default)]
    pub action_surges: Option<u32>,
    #[serde(default)]
    pub indomitable_uses: Option<u32>,
    #[serde(default)]
    pub ki_points: Option<u32>,
    #[serde(default)]
    pub sorcery_points: Option<u32>,
    #[serde(default)]
    pub arcane_recovery_levels: Option<u32>,
    #[serde(default)]
    pub mystic_arcanum_level_6: Option<u32>,
    #[serde(default)]
    pub mystic_arcanum_level_7: Option<u32>,
    #[serde(default)]
    pub mystic_arcanum_level_8: Option<u32>,
    #[serde(default)]
    pub mystic_arcanum_level_9: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct LevelSpellcasting {
    #[serde(default)]
    pub cantrips_known: Option<u32>,
    #[serde(default)]
    pub spells_known: Option<u32>,
    #[serde(default)]
    pub spell_slots_level_1: u32,
    #[serde(default)]
    pub spell_slots_level_2: u32,
    #[serde(default)]
    pub spell_slots_level_3: u32,
    #[serde(default)]
    pub spell_slots_level_4: u32,
    #[serde(default)]
    pub spell_slots_level_5: u32,
    #[serde(default)]
    pub spell_slots_level_6: u32,
    #[serde(default)]
    pub spell_slots_level_7: u32,
    #[serde(default)]
    pub spell_slots_level_8: u32,
    #[serde(default)]
    pub spell_slots_level_9: u32,
}

impl LevelSpellcasting {
    pub fn spell_slots(&self) -> [u32; 9] {
        [
            self.spell_slots_level_1,
            self.spell_slots_level_2,
            self.spell_slots_level_3,
            self.spell_slots_level_4,
            self.spell_slots_level_5,
            self.spell_slots_level_6,
            self.spell_slots_level_7,
            self.spell_slots_level_8,
            self.spell_slots_level_9,
        ]
    }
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
    #[serde(default)]
    pub spells: SpellChoices,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillChoice {
    pub choose: usize,
    pub options: Vec<Skill>,
}
