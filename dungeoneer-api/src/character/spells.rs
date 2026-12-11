use std::fmt;

use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::class::ClassSelection;
use dungeoneer_types::character::spellcasting::{SpellChoices, SpellOrigin};
use dungeoneer_types::character::Character;
use dungeoneer_types::spell::Spell;

use crate::catalog::{ClassCatalog, SpellCatalog};
use crate::character::ability::ability_modifier;
use crate::character::class::selected_subclass;
use crate::character::spellcasting::{
    casting, class_slots, expend_slot, is_pact_magic, level_spellcasting, spell_slots, SlotError,
    SlotKind,
};
use crate::character::{character_level, proficiency_bonus};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preparation {
    Known,
    Prepared,
    Spellbook,
}

pub fn preparation(class: &str) -> Preparation {
    match class {
        "cleric" | "druid" | "paladin" => Preparation::Prepared,
        "wizard" => Preparation::Spellbook,
        _ => Preparation::Known,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SubclassSpells {
    Expanded,
    AlwaysPrepared,
}

fn subclass_spells(subclass: &str) -> Option<SubclassSpells> {
    match subclass {
        "fiend" => Some(SubclassSpells::Expanded),
        "life" | "devotion" => Some(SubclassSpells::AlwaysPrepared),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellList {
    Cantrips,
    Known,
    Spellbook,
    Prepared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellLimits {
    pub preparation: Preparation,
    pub max_level: u32,
    pub cantrips: u32,
    pub known: Option<u32>,
    pub prepared: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpellError {
    NotASpellcaster(String),
    UnknownSpell(String),
    NotOnClassList { spell: String, class: String },
    LevelTooHigh { spell: String, max: u32 },
    TooMany { list: SpellList, allowed: u32 },
    AlreadyChosen(String),
    NotChosen(String),
    NotInSpellbook(String),
    NothingToPrepare(String),
    AlwaysPrepared(String),
}

impl fmt::Display for SpellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpellError::NotASpellcaster(class) => write!(f, "'{class}' can't cast spells yet"),
            SpellError::UnknownSpell(spell) => write!(f, "unknown spell '{spell}'"),
            SpellError::NotOnClassList { spell, class } => {
                write!(f, "'{spell}' is not on the {class} spell list")
            }
            SpellError::LevelTooHigh { spell, max } => {
                write!(
                    f,
                    "'{spell}' is above level {max}, the highest you can cast"
                )
            }
            SpellError::TooMany { list, allowed } => {
                let list = match list {
                    SpellList::Cantrips => "cantrips",
                    SpellList::Known => "known spells",
                    SpellList::Spellbook => "spellbook spells",
                    SpellList::Prepared => "prepared spells",
                };
                write!(f, "already at the limit of {allowed} {list}")
            }
            SpellError::AlreadyChosen(spell) => write!(f, "'{spell}' is already chosen"),
            SpellError::NotChosen(spell) => write!(f, "'{spell}' is not chosen"),
            SpellError::NotInSpellbook(spell) => write!(f, "'{spell}' is not in the spellbook"),
            SpellError::NothingToPrepare(class) => {
                write!(f, "'{class}' knows its spells and doesn't prepare them")
            }
            SpellError::AlwaysPrepared(spell) => {
                write!(f, "'{spell}' is always prepared by the subclass")
            }
        }
    }
}

impl std::error::Error for SpellError {}

pub fn max_spell_level(selection: &ClassSelection, classes: &ClassCatalog) -> u32 {
    if casting(selection, classes).is_none() {
        return 0;
    }
    class_slots(selection, classes)
        .iter()
        .rposition(|&count| count > 0)
        .map_or(0, |i| i as u32 + 1)
}

pub fn spell_limits(
    selection: &ClassSelection,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Option<SpellLimits> {
    let spellcasting = casting(selection, classes)?;
    let level = level_spellcasting(selection, classes);
    let preparation = preparation(&selection.class);
    let modifier = ability_modifier(scores, spellcasting.spellcasting_ability);
    let prepared = (modifier + i64::from(selection.level / spellcasting.level.max(1))).max(1);
    Some(SpellLimits {
        preparation,
        max_level: max_spell_level(selection, classes),
        cantrips: level.and_then(|l| l.cantrips_known).unwrap_or(0),
        known: (preparation == Preparation::Known)
            .then(|| level.and_then(|l| l.spells_known).unwrap_or(0)),
        prepared: (preparation != Preparation::Known).then_some(prepared as u32),
    })
}

fn subclass_kind(
    selection: &ClassSelection,
    classes: &ClassCatalog,
) -> Option<(String, SubclassSpells)> {
    let subclass = selected_subclass(selection, classes).ok()??;
    Some((subclass.index.clone(), subclass_spells(&subclass.index)?))
}

pub fn on_spell_list(selection: &ClassSelection, classes: &ClassCatalog, spell: &Spell) -> bool {
    spell.has_class(&selection.class)
        || subclass_kind(selection, classes).is_some_and(|(subclass, kind)| {
            kind == SubclassSpells::Expanded && spell.has_subclass(&subclass)
        })
}

pub fn always_prepared<'a>(
    selection: &ClassSelection,
    classes: &ClassCatalog,
    spells: &'a SpellCatalog,
) -> Vec<&'a Spell> {
    let Some((subclass, SubclassSpells::AlwaysPrepared)) = subclass_kind(selection, classes) else {
        return Vec::new();
    };
    let max = max_spell_level(selection, classes);
    let mut found: Vec<&Spell> = spells
        .all()
        .filter(|s| s.has_subclass(&subclass) && s.level >= 1 && s.level <= max)
        .collect();
    sort_spells(&mut found);
    found
}

pub fn spell_options<'a>(
    selection: &ClassSelection,
    classes: &ClassCatalog,
    spells: &'a SpellCatalog,
) -> Vec<&'a Spell> {
    let max = max_spell_level(selection, classes);
    let mut found: Vec<&Spell> = spells
        .all()
        .filter(|s| s.level <= max && on_spell_list(selection, classes, s))
        .collect();
    sort_spells(&mut found);
    found
}

fn sort_spells(spells: &mut [&Spell]) {
    spells.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));
}

fn check_choosable(
    selection: &ClassSelection,
    classes: &ClassCatalog,
    spell: &Spell,
    limits: &SpellLimits,
) -> Result<(), SpellError> {
    if !on_spell_list(selection, classes, spell) {
        return Err(SpellError::NotOnClassList {
            spell: spell.index.clone(),
            class: selection.class.clone(),
        });
    }
    if spell.level > limits.max_level {
        return Err(SpellError::LevelTooHigh {
            spell: spell.index.clone(),
            max: limits.max_level,
        });
    }
    Ok(())
}

fn list_mut(choices: &mut SpellChoices, list: SpellList) -> &mut Vec<String> {
    match list {
        SpellList::Cantrips => &mut choices.cantrips,
        SpellList::Known => &mut choices.known,
        SpellList::Spellbook => &mut choices.spellbook,
        SpellList::Prepared => &mut choices.prepared,
    }
}

fn allowed(limits: &SpellLimits, list: SpellList) -> Option<u32> {
    match list {
        SpellList::Cantrips => Some(limits.cantrips),
        SpellList::Known => limits.known,
        SpellList::Spellbook => None,
        SpellList::Prepared => limits.prepared,
    }
}

fn caster<'c>(
    character: &'c mut Character,
    class: &str,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Result<(&'c mut ClassSelection, SpellLimits), SpellError> {
    let selection = character
        .classes
        .iter_mut()
        .find(|s| s.class == class)
        .ok_or_else(|| SpellError::NotASpellcaster(class.to_string()))?;
    let limits = spell_limits(selection, classes, scores)
        .ok_or_else(|| SpellError::NotASpellcaster(class.to_string()))?;
    Ok((selection, limits))
}

fn push_limited(
    choices: &mut SpellChoices,
    list: SpellList,
    limits: &SpellLimits,
    spell: &str,
) -> Result<(), SpellError> {
    let chosen = list_mut(choices, list);
    if chosen.iter().any(|s| s == spell) {
        return Err(SpellError::AlreadyChosen(spell.to_string()));
    }
    if let Some(allowed) = allowed(limits, list) {
        if chosen.len() as u32 >= allowed {
            return Err(SpellError::TooMany { list, allowed });
        }
    }
    chosen.push(spell.to_string());
    Ok(())
}

pub fn add_spell(
    character: &mut Character,
    class: &str,
    spell: &str,
    classes: &ClassCatalog,
    spells: &SpellCatalog,
    scores: &AbilityScores,
) -> Result<SpellList, SpellError> {
    let found = spells
        .get(spell)
        .ok_or_else(|| SpellError::UnknownSpell(spell.to_string()))?;
    let (selection, limits) = caster(character, class, classes, scores)?;
    check_choosable(selection, classes, found, &limits)?;
    if always_prepared(selection, classes, spells)
        .iter()
        .any(|s| s.index == spell)
    {
        return Err(SpellError::AlwaysPrepared(spell.to_string()));
    }
    let list = if found.is_cantrip() {
        SpellList::Cantrips
    } else {
        match limits.preparation {
            Preparation::Known => SpellList::Known,
            Preparation::Prepared => SpellList::Prepared,
            Preparation::Spellbook => SpellList::Spellbook,
        }
    };
    push_limited(&mut selection.spells, list, &limits, spell)?;
    Ok(list)
}

pub fn remove_spell(
    character: &mut Character,
    class: &str,
    spell: &str,
) -> Result<SpellList, SpellError> {
    let selection = character
        .classes
        .iter_mut()
        .find(|s| s.class == class)
        .ok_or_else(|| SpellError::NotASpellcaster(class.to_string()))?;
    let choices = &mut selection.spells;
    for list in [
        SpellList::Cantrips,
        SpellList::Known,
        SpellList::Spellbook,
        SpellList::Prepared,
    ] {
        let chosen = list_mut(choices, list);
        if let Some(i) = chosen.iter().position(|s| s == spell) {
            chosen.remove(i);
            if list == SpellList::Spellbook {
                choices.prepared.retain(|s| s != spell);
            }
            return Ok(list);
        }
    }
    Err(SpellError::NotChosen(spell.to_string()))
}

pub fn set_prepared(
    character: &mut Character,
    class: &str,
    spell: &str,
    prepared: bool,
    classes: &ClassCatalog,
    spells: &SpellCatalog,
    scores: &AbilityScores,
) -> Result<(), SpellError> {
    let (selection, limits) = caster(character, class, classes, scores)?;
    match limits.preparation {
        Preparation::Known => Err(SpellError::NothingToPrepare(class.to_string())),
        Preparation::Prepared if prepared => {
            add_spell(character, class, spell, classes, spells, scores).map(|_| ())
        }
        Preparation::Prepared | Preparation::Spellbook if !prepared => {
            let chosen = &mut selection.spells.prepared;
            let before = chosen.len();
            chosen.retain(|s| s != spell);
            if chosen.len() == before {
                return Err(SpellError::NotChosen(spell.to_string()));
            }
            Ok(())
        }
        _ => {
            if !selection.spells.spellbook.iter().any(|s| s == spell) {
                return Err(SpellError::NotInSpellbook(spell.to_string()));
            }
            push_limited(&mut selection.spells, SpellList::Prepared, &limits, spell)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellSource {
    Cantrip,
    Known,
    Spellbook,
    Prepared,
    AlwaysPrepared,
    Granted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpellFrom {
    Class(String),
    Grant(SpellOrigin),
}

impl SpellFrom {
    fn sort_key(&self) -> &str {
        match self {
            SpellFrom::Class(class) => class,
            SpellFrom::Grant(SpellOrigin::Race(name) | SpellOrigin::Other(name)) => name,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellHit {
    Attack(i64),
    Save { ability: Ability, dc: i64 },
}

pub fn spell_attack_bonus(character: &Character, scores: &AbilityScores, ability: Ability) -> i64 {
    proficiency_bonus(character_level(character)) + ability_modifier(scores, ability)
}

pub fn spell_save_dc(character: &Character, scores: &AbilityScores, ability: Ability) -> i64 {
    8 + spell_attack_bonus(character, scores, ability)
}

pub fn spell_hit(
    spell: &Spell,
    ability: Ability,
    character: &Character,
    scores: &AbilityScores,
) -> Option<SpellHit> {
    if spell.attack_type.is_some() {
        return Some(SpellHit::Attack(spell_attack_bonus(
            character, scores, ability,
        )));
    }
    spell.dc.as_ref().map(|save| SpellHit::Save {
        ability: save.ability,
        dc: spell_save_dc(character, scores, ability),
    })
}

#[derive(Debug, Clone)]
pub struct CharacterSpell<'a> {
    pub spell: &'a Spell,
    pub from: SpellFrom,
    pub source: SpellSource,
    pub castable: bool,
    pub ability: Ability,
    pub hit: Option<SpellHit>,
}

pub fn character_spells<'a>(
    character: &Character,
    classes: &ClassCatalog,
    spells: &'a SpellCatalog,
    scores: &AbilityScores,
) -> Vec<CharacterSpell<'a>> {
    let mut found: Vec<CharacterSpell<'a>> = Vec::new();
    let mut add = |index: &str, from: &SpellFrom, ability: Ability, source, castable| {
        let Some(spell) = spells.get(index) else {
            return;
        };
        let duplicate = found
            .iter()
            .any(|f| f.from == *from && f.spell.index == spell.index);
        if !duplicate {
            found.push(CharacterSpell {
                spell,
                from: from.clone(),
                source,
                castable,
                ability,
                hit: spell_hit(spell, ability, character, scores),
            });
        }
    };
    for selection in &character.classes {
        let Some(spellcasting) = casting(selection, classes) else {
            continue;
        };
        let from = SpellFrom::Class(selection.class.clone());
        let ability = spellcasting.spellcasting_ability;
        let choices = &selection.spells;
        for spell in &choices.cantrips {
            add(spell, &from, ability, SpellSource::Cantrip, true);
        }
        for spell in always_prepared(selection, classes, spells) {
            add(
                &spell.index,
                &from,
                ability,
                SpellSource::AlwaysPrepared,
                true,
            );
        }
        match preparation(&selection.class) {
            Preparation::Known => {
                for spell in &choices.known {
                    add(spell, &from, ability, SpellSource::Known, true);
                }
            }
            Preparation::Prepared => {
                for spell in &choices.prepared {
                    add(spell, &from, ability, SpellSource::Prepared, true);
                }
            }
            Preparation::Spellbook => {
                for spell in &choices.spellbook {
                    let prepared = choices.prepared.contains(spell);
                    add(spell, &from, ability, SpellSource::Spellbook, prepared);
                }
            }
        }
    }
    for grant in &character.spell_grants {
        let from = SpellFrom::Grant(grant.origin.clone());
        for spell in &grant.spells {
            add(spell, &from, grant.ability, SpellSource::Granted, true);
        }
    }
    found.sort_by(|a, b| {
        (a.spell.level, &a.spell.name, a.from.sort_key()).cmp(&(
            b.spell.level,
            &b.spell.name,
            b.from.sort_key(),
        ))
    });
    found
}

pub fn spell_problems(
    selection: &ClassSelection,
    classes: &ClassCatalog,
    spells: &SpellCatalog,
    scores: &AbilityScores,
) -> Vec<SpellError> {
    let mut problems = Vec::new();
    let Some(limits) = spell_limits(selection, classes, scores) else {
        let choices = &selection.spells;
        if choices != &SpellChoices::default() {
            problems.push(SpellError::NotASpellcaster(selection.class.clone()));
        }
        return problems;
    };
    let choices = &selection.spells;
    for list in [
        SpellList::Cantrips,
        SpellList::Known,
        SpellList::Spellbook,
        SpellList::Prepared,
    ] {
        let chosen = match list {
            SpellList::Cantrips => &choices.cantrips,
            SpellList::Known => &choices.known,
            SpellList::Spellbook => &choices.spellbook,
            SpellList::Prepared => &choices.prepared,
        };
        let used = matches!(
            (list, limits.preparation),
            (SpellList::Cantrips, _)
                | (SpellList::Known, Preparation::Known)
                | (SpellList::Spellbook, Preparation::Spellbook)
                | (
                    SpellList::Prepared,
                    Preparation::Prepared | Preparation::Spellbook
                )
        );
        if !used && !chosen.is_empty() {
            problems.push(SpellError::NothingToPrepare(selection.class.clone()));
            continue;
        }
        if let Some(allowed) = allowed(&limits, list) {
            if chosen.len() as u32 > allowed {
                problems.push(SpellError::TooMany { list, allowed });
            }
        }
        for index in chosen {
            match spells.get(index) {
                None => problems.push(SpellError::UnknownSpell(index.clone())),
                Some(spell) => {
                    if let Err(e) = check_choosable(selection, classes, spell, &limits) {
                        problems.push(e);
                    }
                }
            }
            if list == SpellList::Prepared
                && limits.preparation == Preparation::Spellbook
                && !choices.spellbook.contains(index)
            {
                problems.push(SpellError::NotInSpellbook(index.clone()));
            }
        }
    }
    problems
}

pub fn cast_spell(
    character: &mut Character,
    from: &SpellFrom,
    spell: &Spell,
    classes: &ClassCatalog,
) -> Result<Option<SlotKind>, SlotError> {
    let SpellFrom::Class(class) = from else {
        return Ok(None);
    };
    if spell.is_cantrip() {
        return Ok(None);
    }
    let slots = spell_slots(character, classes);
    let pact = character
        .classes
        .iter()
        .find(|s| s.class == *class)
        .is_some_and(is_pact_magic);
    let kind = match slots.pact {
        Some(pact_slots) if pact && pact_slots.level >= spell.level => SlotKind::Pact,
        _ => SlotKind::Spell(spell.level),
    };
    expend_slot(&mut character.expended_slots, &slots, kind)?;
    Ok(Some(kind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;

    fn caster(class: &str, level: u32, subclass: Option<&str>) -> Character {
        let mut character = Character {
            classes: vec![ClassSelection {
                class: class.to_string(),
                subclass: subclass.map(str::to_string),
                level,
                ..Default::default()
            }],
            ..Default::default()
        };
        character.base_scores = AbilityScores {
            str: 10,
            dex: 10,
            con: 10,
            int: 16,
            wis: 16,
            cha: 16,
        };
        character
    }

    fn limits(character: &Character, catalog: &Catalog) -> SpellLimits {
        spell_limits(
            &character.classes[0],
            &catalog.classes,
            &character.base_scores,
        )
        .unwrap()
    }

    fn add(
        character: &mut Character,
        catalog: &Catalog,
        spell: &str,
    ) -> Result<SpellList, SpellError> {
        let class = character.classes[0].class.clone();
        let scores = character.base_scores;
        add_spell(
            character,
            &class,
            spell,
            &catalog.classes,
            &catalog.spells,
            &scores,
        )
    }

    #[test]
    fn limits_per_kind_of_caster() {
        let catalog = Catalog::load().unwrap();
        let sorcerer = limits(&caster("sorcerer", 13, None), &catalog);
        assert_eq!(
            sorcerer,
            SpellLimits {
                preparation: Preparation::Known,
                max_level: 7,
                cantrips: 6,
                known: Some(13),
                prepared: None
            }
        );
        let wizard = limits(&caster("wizard", 5, None), &catalog);
        assert_eq!(
            (wizard.max_level, wizard.prepared, wizard.known),
            (3, Some(3 + 5), None)
        );
        let paladin = limits(&caster("paladin", 5, None), &catalog);
        assert_eq!(
            (paladin.max_level, paladin.prepared, paladin.cantrips),
            (2, Some(3 + 2), 0)
        );
        assert!(spell_limits(
            &caster("paladin", 1, None).classes[0],
            &catalog.classes,
            &AbilityScores::default()
        )
        .is_none());
        let weak = spell_limits(
            &caster("cleric", 1, None).classes[0],
            &catalog.classes,
            &AbilityScores::default(),
        )
        .unwrap();
        assert_eq!(weak.prepared, Some(1));
    }

    #[test]
    fn sorcerers_learn_from_their_list() {
        let catalog = Catalog::load().unwrap();
        let mut sorcerer = caster("sorcerer", 1, None);
        assert_eq!(
            add(&mut sorcerer, &catalog, "fire-bolt"),
            Ok(SpellList::Cantrips)
        );
        assert_eq!(
            add(&mut sorcerer, &catalog, "magic-missile"),
            Ok(SpellList::Known)
        );
        assert_eq!(
            add(&mut sorcerer, &catalog, "magic-missile"),
            Err(SpellError::AlreadyChosen("magic-missile".to_string()))
        );
        assert_eq!(
            add(&mut sorcerer, &catalog, "cure-wounds"),
            Err(SpellError::NotOnClassList {
                spell: "cure-wounds".to_string(),
                class: "sorcerer".to_string()
            })
        );
        assert_eq!(
            add(&mut sorcerer, &catalog, "fireball"),
            Err(SpellError::LevelTooHigh {
                spell: "fireball".to_string(),
                max: 1
            })
        );
        assert_eq!(add(&mut sorcerer, &catalog, "shield"), Ok(SpellList::Known));
        assert_eq!(
            add(&mut sorcerer, &catalog, "sleep"),
            Err(SpellError::TooMany {
                list: SpellList::Known,
                allowed: 2
            })
        );
        assert_eq!(
            add(&mut sorcerer, &catalog, "dragons-breath"),
            Err(SpellError::UnknownSpell("dragons-breath".to_string()))
        );
        assert_eq!(
            sorcerer.classes[0].spells.known,
            ["magic-missile", "shield"]
        );
        assert_eq!(
            remove_spell(&mut sorcerer, "sorcerer", "shield"),
            Ok(SpellList::Known)
        );
        assert_eq!(
            remove_spell(&mut sorcerer, "sorcerer", "shield"),
            Err(SpellError::NotChosen("shield".to_string()))
        );
    }

    #[test]
    fn wizards_prepare_from_their_spellbook() {
        let catalog = Catalog::load().unwrap();
        let mut wizard = caster("wizard", 1, None);
        let scores = wizard.base_scores;
        let prepare = |wizard: &mut Character, spell: &str, on: bool| {
            set_prepared(
                wizard,
                "wizard",
                spell,
                on,
                &catalog.classes,
                &catalog.spells,
                &scores,
            )
        };
        for spell in [
            "magic-missile",
            "shield",
            "sleep",
            "mage-armor",
            "detect-magic",
        ] {
            assert_eq!(add(&mut wizard, &catalog, spell), Ok(SpellList::Spellbook));
        }
        assert_eq!(
            prepare(&mut wizard, "burning-hands", true),
            Err(SpellError::NotInSpellbook("burning-hands".to_string()))
        );
        for spell in ["magic-missile", "shield", "sleep", "mage-armor"] {
            prepare(&mut wizard, spell, true).unwrap();
        }
        assert_eq!(
            prepare(&mut wizard, "detect-magic", true),
            Err(SpellError::TooMany {
                list: SpellList::Prepared,
                allowed: 4
            })
        );
        let castable: Vec<&str> = character_spells(
            &wizard,
            &catalog.classes,
            &catalog.spells,
            &wizard.base_scores,
        )
        .iter()
        .filter(|s| s.castable)
        .map(|s| s.spell.index.as_str())
        .collect();
        assert_eq!(castable, ["mage-armor", "magic-missile", "shield", "sleep"]);

        prepare(&mut wizard, "sleep", false).unwrap();
        remove_spell(&mut wizard, "wizard", "shield").unwrap();
        assert_eq!(
            wizard.classes[0].spells.prepared,
            ["magic-missile", "mage-armor"]
        );
    }

    #[test]
    fn clerics_prepare_from_the_whole_list_and_get_domain_spells() {
        let catalog = Catalog::load().unwrap();
        let mut cleric = caster("cleric", 3, Some("life"));
        assert_eq!(
            add(&mut cleric, &catalog, "healing-word"),
            Ok(SpellList::Prepared)
        );
        assert_eq!(
            add(&mut cleric, &catalog, "bless"),
            Err(SpellError::AlwaysPrepared("bless".to_string()))
        );
        let found = character_spells(
            &cleric,
            &catalog.classes,
            &catalog.spells,
            &cleric.base_scores,
        );
        let always: Vec<&str> = found
            .iter()
            .filter(|s| s.source == SpellSource::AlwaysPrepared)
            .map(|s| s.spell.index.as_str())
            .collect();
        assert_eq!(
            always,
            [
                "bless",
                "cure-wounds",
                "lesser-restoration",
                "spiritual-weapon"
            ]
        );

        let scores = cleric.base_scores;
        assert_eq!(
            set_prepared(
                &mut cleric,
                "cleric",
                "healing-word",
                false,
                &catalog.classes,
                &catalog.spells,
                &scores
            ),
            Ok(())
        );
        assert!(cleric.classes[0].spells.prepared.is_empty());
    }

    #[test]
    fn fiend_warlocks_get_an_expanded_list() {
        let catalog = Catalog::load().unwrap();
        let mut warlock = caster("warlock", 5, Some("fiend"));
        assert_eq!(
            add(&mut warlock, &catalog, "fireball"),
            Ok(SpellList::Known)
        );
        let mut plain = caster("warlock", 5, None);
        assert!(add(&mut plain, &catalog, "fireball").is_err());
        let scores = warlock.base_scores;
        assert_eq!(
            set_prepared(
                &mut warlock,
                "warlock",
                "fireball",
                true,
                &catalog.classes,
                &catalog.spells,
                &scores
            ),
            Err(SpellError::NothingToPrepare("warlock".to_string()))
        );
    }

    #[test]
    fn casting_uses_the_right_slot() {
        let catalog = Catalog::load().unwrap();
        let fire_bolt = catalog.spells.get("fire-bolt").unwrap();
        let shield = catalog.spells.get("shield").unwrap();
        let mut sorcerer = caster("sorcerer", 3, None);
        let from = SpellFrom::Class("sorcerer".to_string());
        assert_eq!(
            cast_spell(&mut sorcerer, &from, fire_bolt, &catalog.classes),
            Ok(None)
        );
        assert_eq!(
            cast_spell(&mut sorcerer, &from, shield, &catalog.classes),
            Ok(Some(SlotKind::Spell(1)))
        );
        assert_eq!(sorcerer.expended_slots.spell_slots[0], 1);

        let granted = SpellFrom::Grant(SpellOrigin::Other("Magic Initiate".to_string()));
        assert_eq!(
            cast_spell(&mut sorcerer, &granted, shield, &catalog.classes),
            Ok(None)
        );
        assert_eq!(sorcerer.expended_slots.spell_slots[0], 1);

        let mut warlock = caster("warlock", 5, None);
        let burning_hands = catalog.spells.get("burning-hands").unwrap();
        assert_eq!(
            cast_spell(
                &mut warlock,
                &SpellFrom::Class("warlock".to_string()),
                burning_hands,
                &catalog.classes
            ),
            Ok(Some(SlotKind::Pact))
        );
    }

    #[test]
    fn granted_spells_use_their_own_ability() {
        let catalog = Catalog::load().unwrap();
        let mut samson = caster("sorcerer", 3, None);
        samson.base_scores.int = 12;
        add(&mut samson, &catalog, "fire-bolt").unwrap();
        add(&mut samson, &catalog, "burning-hands").unwrap();
        let high_elf = SpellOrigin::Race("high-elf-cantrip".to_string());
        crate::character::spell_grants::add_granted_spell(
            &mut samson,
            &high_elf,
            Ability::Int,
            "fire-bolt",
            &catalog.spells,
        )
        .unwrap();

        let found = character_spells(
            &samson,
            &catalog.classes,
            &catalog.spells,
            &samson.base_scores,
        );
        let summary: Vec<(&str, &SpellFrom, Option<SpellHit>)> = found
            .iter()
            .map(|s| (s.spell.index.as_str(), &s.from, s.hit))
            .collect();
        let sorcerer = SpellFrom::Class("sorcerer".to_string());
        let granted = SpellFrom::Grant(high_elf);
        assert_eq!(
            summary,
            [
                ("fire-bolt", &granted, Some(SpellHit::Attack(3))),
                ("fire-bolt", &sorcerer, Some(SpellHit::Attack(5))),
                (
                    "burning-hands",
                    &sorcerer,
                    Some(SpellHit::Save {
                        ability: Ability::Dex,
                        dc: 13
                    })
                ),
            ]
        );
        assert_eq!(found[0].source, SpellSource::Granted);
        assert_eq!(found[0].ability, Ability::Int);
    }

    #[test]
    fn spells_without_attack_or_save_have_no_hit() {
        let catalog = Catalog::load().unwrap();
        let character = caster("cleric", 1, None);
        let thaumaturgy = catalog.spells.get("thaumaturgy").unwrap();
        assert_eq!(
            spell_hit(
                thaumaturgy,
                Ability::Wis,
                &character,
                &character.base_scores
            ),
            None
        );
    }

    #[test]
    fn problems_in_hand_edited_saves() {
        let catalog = Catalog::load().unwrap();
        let mut sorcerer = caster("sorcerer", 1, None);
        sorcerer.classes[0].spells.known = vec![
            "fireball".to_string(),
            "cure-wounds".to_string(),
            "nope".to_string(),
        ];
        sorcerer.classes[0].spells.prepared = vec!["shield".to_string()];
        let problems = spell_problems(
            &sorcerer.classes[0],
            &catalog.classes,
            &catalog.spells,
            &sorcerer.base_scores,
        );
        assert!(problems.contains(&SpellError::TooMany {
            list: SpellList::Known,
            allowed: 2
        }));
        assert!(problems.contains(&SpellError::UnknownSpell("nope".to_string())));
        assert!(problems.contains(&SpellError::NothingToPrepare("sorcerer".to_string())));
        assert_eq!(problems.len(), 5);
    }
}
