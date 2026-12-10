use std::collections::HashMap;

use dungeoneer_types::spell::Spell;

const SPELLS_JSON: &str = include_str!("../../data/5e-SRD-Spells.json");

pub struct SpellCatalog {
    spells: HashMap<String, Spell>,
}

impl SpellCatalog {
    pub fn load() -> Result<SpellCatalog, serde_json::Error> {
        SpellCatalog::from_json(SPELLS_JSON)
    }

    pub fn from_json(spells_json: &str) -> Result<SpellCatalog, serde_json::Error> {
        let spells: Vec<Spell> = serde_json::from_str(spells_json)?;
        Ok(SpellCatalog {
            spells: spells.into_iter().map(|s| (s.index.clone(), s)).collect(),
        })
    }

    pub fn get(&self, index: &str) -> Option<&Spell> {
        self.spells.get(index)
    }

    pub fn all(&self) -> impl Iterator<Item = &Spell> {
        self.spells.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_the_srd_spells() {
        let spells = SpellCatalog::load().unwrap();
        assert_eq!(spells.all().count(), 319);
        let fire_bolt = spells.get("fire-bolt").unwrap();
        assert!(fire_bolt.is_cantrip());
        assert!(fire_bolt.has_class("sorcerer"));
        assert!(!fire_bolt.has_class("cleric"));
        let fireball = spells.get("fireball").unwrap();
        assert_eq!(
            (fireball.level, fireball.school.name.as_str()),
            (3, "Evocation")
        );
        assert!(fireball.has_subclass("fiend"));
    }
}
