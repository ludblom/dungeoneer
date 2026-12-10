use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ability {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

impl Ability {
    pub const ALL: [Ability; 6] = [
        Ability::Str,
        Ability::Dex,
        Ability::Con,
        Ability::Int,
        Ability::Wis,
        Ability::Cha,
    ];
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct AbilityScores {
    pub str: i64,
    pub dex: i64,
    pub con: i64,
    pub int: i64,
    pub wis: i64,
    pub cha: i64,
}

impl AbilityScores {
    pub fn get(&self, ability: Ability) -> i64 {
        match ability {
            Ability::Str => self.str,
            Ability::Dex => self.dex,
            Ability::Con => self.con,
            Ability::Int => self.int,
            Ability::Wis => self.wis,
            Ability::Cha => self.cha,
        }
    }

    pub fn get_mut(&mut self, ability: Ability) -> &mut i64 {
        match ability {
            Ability::Str => &mut self.str,
            Ability::Dex => &mut self.dex,
            Ability::Con => &mut self.con,
            Ability::Int => &mut self.int,
            Ability::Wis => &mut self.wis,
            Ability::Cha => &mut self.cha,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub struct AbilityBonus {
    #[serde(rename = "ability_score", deserialize_with = "ability_from_ref")]
    pub ability: Ability,
    pub bonus: i64,
}

#[derive(Deserialize)]
struct AbilityRef {
    index: Ability,
}

pub fn ability_from_ref<'de, D: Deserializer<'de>>(d: D) -> Result<Ability, D::Error> {
    Ok(AbilityRef::deserialize(d)?.index)
}

pub fn abilities_from_refs<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Ability>, D::Error> {
    let refs = Vec::<AbilityRef>::deserialize(d)?;
    Ok(refs.into_iter().map(|r| r.index).collect())
}
