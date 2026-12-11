use dungeoneer_types::character::ability::Ability;
use dungeoneer_types::character::spellcasting::{SpellGrant, SpellOrigin};
use dungeoneer_types::character::Character;

use crate::catalog::{RaceCatalog, SpellCatalog};
use crate::character::race::racial_traits;
use crate::character::spells::SpellError;

pub fn race_spell_ability(trait_index: &str) -> Option<Ability> {
    match trait_index {
        "high-elf-cantrip" => Some(Ability::Int),
        "infernal-legacy" => Some(Ability::Cha),
        _ => None,
    }
}

pub fn spell_origins(character: &Character, races: &RaceCatalog) -> Vec<(SpellOrigin, Ability)> {
    let stored = |origin: &SpellOrigin| {
        character
            .spell_grants
            .iter()
            .find(|grant| grant.origin == *origin)
            .map(|grant| grant.ability)
    };
    let mut origins: Vec<(SpellOrigin, Ability)> = racial_traits(&character.race, races)
        .into_iter()
        .filter_map(|racial_trait| {
            let origin = SpellOrigin::Race(racial_trait.index.clone());
            let ability = stored(&origin).or(race_spell_ability(&racial_trait.index))?;
            Some((origin, ability))
        })
        .collect();
    for grant in &character.spell_grants {
        if !origins.iter().any(|(origin, _)| *origin == grant.origin) {
            origins.push((grant.origin.clone(), grant.ability));
        }
    }
    origins
}

pub fn add_granted_spell(
    character: &mut Character,
    origin: &SpellOrigin,
    ability: Ability,
    spell: &str,
    spells: &SpellCatalog,
) -> Result<(), SpellError> {
    if spells.get(spell).is_none() {
        return Err(SpellError::UnknownSpell(spell.to_string()));
    }
    match character
        .spell_grants
        .iter_mut()
        .find(|grant| grant.origin == *origin)
    {
        Some(grant) if grant.spells.iter().any(|s| s == spell) => {
            Err(SpellError::AlreadyChosen(spell.to_string()))
        }
        Some(grant) => {
            grant.spells.push(spell.to_string());
            Ok(())
        }
        None => {
            character.spell_grants.push(SpellGrant {
                origin: origin.clone(),
                ability,
                spells: vec![spell.to_string()],
            });
            Ok(())
        }
    }
}

pub fn remove_granted_spell(
    character: &mut Character,
    origin: &SpellOrigin,
    spell: &str,
) -> Result<(), SpellError> {
    let not_chosen = || SpellError::NotChosen(spell.to_string());
    let grant = character
        .spell_grants
        .iter_mut()
        .find(|grant| grant.origin == *origin)
        .ok_or_else(not_chosen)?;
    let before = grant.spells.len();
    grant.spells.retain(|s| s != spell);
    if grant.spells.len() == before {
        return Err(not_chosen());
    }
    if grant.spells.is_empty() {
        character
            .spell_grants
            .retain(|grant| grant.origin != *origin);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn high_elf() -> Character {
        let mut character = Character::default();
        character.race.race = "elf".to_string();
        character.race.subrace = Some("high-elf".to_string());
        character
    }

    fn high_elf_cantrip() -> SpellOrigin {
        SpellOrigin::Race("high-elf-cantrip".to_string())
    }

    #[test]
    fn high_elf_and_tiefling_have_spell_origins() {
        let catalog = Catalog::load().unwrap();
        assert_eq!(
            spell_origins(&high_elf(), &catalog.races),
            [(high_elf_cantrip(), Ability::Int)]
        );

        let mut tiefling = Character::default();
        tiefling.race.race = "tiefling".to_string();
        assert_eq!(
            spell_origins(&tiefling, &catalog.races),
            [(
                SpellOrigin::Race("infernal-legacy".to_string()),
                Ability::Cha
            )]
        );

        let mut dwarf = Character::default();
        dwarf.race.race = "dwarf".to_string();
        assert!(spell_origins(&dwarf, &catalog.races).is_empty());
    }

    #[test]
    fn own_origins_are_listed_after_racial_ones() {
        let catalog = Catalog::load().unwrap();
        let mut elf = high_elf();
        let initiate = SpellOrigin::Other("Magic Initiate".to_string());
        add_granted_spell(
            &mut elf,
            &initiate,
            Ability::Wis,
            "guidance",
            &catalog.spells,
        )
        .unwrap();
        assert_eq!(
            spell_origins(&elf, &catalog.races),
            [(high_elf_cantrip(), Ability::Int), (initiate, Ability::Wis)]
        );
    }

    #[test]
    fn add_and_remove_granted_spells() {
        let catalog = Catalog::load().unwrap();
        let mut elf = high_elf();
        let origin = high_elf_cantrip();
        add_granted_spell(
            &mut elf,
            &origin,
            Ability::Int,
            "fire-bolt",
            &catalog.spells,
        )
        .unwrap();
        assert_eq!(
            add_granted_spell(
                &mut elf,
                &origin,
                Ability::Int,
                "fire-bolt",
                &catalog.spells
            ),
            Err(SpellError::AlreadyChosen("fire-bolt".to_string()))
        );
        assert_eq!(
            add_granted_spell(
                &mut elf,
                &origin,
                Ability::Int,
                "no-such-spell",
                &catalog.spells
            ),
            Err(SpellError::UnknownSpell("no-such-spell".to_string()))
        );
        add_granted_spell(&mut elf, &origin, Ability::Cha, "fireball", &catalog.spells).unwrap();
        assert_eq!(elf.spell_grants.len(), 1);
        assert_eq!(elf.spell_grants[0].ability, Ability::Int);
        assert_eq!(elf.spell_grants[0].spells, ["fire-bolt", "fireball"]);

        remove_granted_spell(&mut elf, &origin, "fireball").unwrap();
        assert_eq!(
            remove_granted_spell(&mut elf, &origin, "fireball"),
            Err(SpellError::NotChosen("fireball".to_string()))
        );
        remove_granted_spell(&mut elf, &origin, "fire-bolt").unwrap();
        assert!(elf.spell_grants.is_empty());
    }
}
