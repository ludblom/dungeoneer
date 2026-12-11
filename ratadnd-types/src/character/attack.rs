use crate::character::ability::Ability;
use crate::equipment::weapons::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attack {
    pub name: String,
    pub item: Option<String>,
    pub base_weapon: Option<String>,
    pub ability: Ability,
    pub proficient: bool,
    pub magic_bonus: i64,
    pub reach: Option<u32>,
    pub range: Option<Range>,
    pub to_hit: i64,
    pub damage: Option<AttackDamage>,
    pub two_handed_damage: Option<AttackDamage>,
    pub properties: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackDamage {
    pub dice: Option<String>,
    pub bonus: i64,
    pub damage_type: String,
}
