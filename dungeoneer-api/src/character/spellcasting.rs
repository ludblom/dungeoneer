use std::fmt;

use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::class::{ClassSelection, ClassSpellcasting, LevelSpellcasting};
use dungeoneer_types::character::spellcasting::ExpendedSlots;
use dungeoneer_types::character::Character;

use crate::catalog::ClassCatalog;
use crate::character::ability::ability_modifier;
use crate::character::class::selected_class;
use crate::character::{character_level, proficiency_bonus};

const PACT_MAGIC_CLASSES: &[&str] = &["warlock"];

const MULTICLASS_SLOTS: [[u32; 9]; 20] = [
    [2, 0, 0, 0, 0, 0, 0, 0, 0],
    [3, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, 2, 0, 0, 0, 0, 0, 0, 0],
    [4, 3, 0, 0, 0, 0, 0, 0, 0],
    [4, 3, 2, 0, 0, 0, 0, 0, 0],
    [4, 3, 3, 0, 0, 0, 0, 0, 0],
    [4, 3, 3, 1, 0, 0, 0, 0, 0],
    [4, 3, 3, 2, 0, 0, 0, 0, 0],
    [4, 3, 3, 3, 1, 0, 0, 0, 0],
    [4, 3, 3, 3, 2, 0, 0, 0, 0],
    [4, 3, 3, 3, 2, 1, 0, 0, 0],
    [4, 3, 3, 3, 2, 1, 0, 0, 0],
    [4, 3, 3, 3, 2, 1, 1, 0, 0],
    [4, 3, 3, 3, 2, 1, 1, 0, 0],
    [4, 3, 3, 3, 2, 1, 1, 1, 0],
    [4, 3, 3, 3, 2, 1, 1, 1, 0],
    [4, 3, 3, 3, 2, 1, 1, 1, 1],
    [4, 3, 3, 3, 3, 1, 1, 1, 1],
    [4, 3, 3, 3, 3, 2, 1, 1, 1],
    [4, 3, 3, 3, 3, 2, 2, 1, 1],
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spellcaster {
    pub class: String,
    pub name: String,
    pub ability: Ability,
    pub attack_bonus: i64,
    pub save_dc: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpellSlots {
    pub spell_slots: [u32; 9],
    pub pact: Option<PactSlots>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PactSlots {
    pub count: u32,
    pub level: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    Spell(u32),
    Pact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotError {
    NoSuchSlot(SlotKind),
    NoneLeft(SlotKind),
    NoneExpended(SlotKind),
}

impl fmt::Display for SlotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = |kind: &SlotKind| match kind {
            SlotKind::Spell(level) => format!("level {level} spell slots"),
            SlotKind::Pact => "pact magic slots".to_string(),
        };
        match self {
            SlotError::NoSuchSlot(kind) => write!(f, "you have no {}", name(kind)),
            SlotError::NoneLeft(kind) => write!(f, "no {} left", name(kind)),
            SlotError::NoneExpended(kind) => write!(f, "all {} are already unused", name(kind)),
        }
    }
}

impl std::error::Error for SlotError {}

pub(crate) fn casting<'a>(
    selection: &ClassSelection,
    classes: &'a ClassCatalog,
) -> Option<&'a ClassSpellcasting> {
    let spellcasting = selected_class(selection, classes)
        .ok()?
        .spellcasting
        .as_ref()?;
    (selection.level >= spellcasting.level).then_some(spellcasting)
}

pub(crate) fn is_pact_magic(selection: &ClassSelection) -> bool {
    PACT_MAGIC_CLASSES.contains(&selection.class.as_str())
}

pub fn spellcasters(
    character: &Character,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Vec<Spellcaster> {
    let proficiency = proficiency_bonus(character_level(character));
    character
        .classes
        .iter()
        .filter_map(|selection| {
            let spellcasting = casting(selection, classes)?;
            let class = selected_class(selection, classes).ok()?;
            let ability = spellcasting.spellcasting_ability;
            let modifier = ability_modifier(scores, ability);
            Some(Spellcaster {
                class: class.index.clone(),
                name: class.name.clone(),
                ability,
                attack_bonus: proficiency + modifier,
                save_dc: 8 + proficiency + modifier,
            })
        })
        .collect()
}

pub(crate) fn level_spellcasting<'a>(
    selection: &ClassSelection,
    classes: &'a ClassCatalog,
) -> Option<&'a LevelSpellcasting> {
    classes
        .class_levels(&selection.class)
        .into_iter()
        .find(|level| level.level == selection.level)
        .and_then(|level| level.spellcasting.as_ref())
}

pub(crate) fn class_slots(selection: &ClassSelection, classes: &ClassCatalog) -> [u32; 9] {
    level_spellcasting(selection, classes)
        .map(LevelSpellcasting::spell_slots)
        .unwrap_or_default()
}

pub fn spell_slots(character: &Character, classes: &ClassCatalog) -> SpellSlots {
    let casters: Vec<(&ClassSelection, &ClassSpellcasting)> = character
        .classes
        .iter()
        .filter_map(|selection| Some((selection, casting(selection, classes)?)))
        .collect();

    let pact = casters
        .iter()
        .find(|(selection, _)| is_pact_magic(selection))
        .and_then(|(selection, _)| {
            let slots = class_slots(selection, classes);
            let index = slots.iter().position(|&count| count > 0)?;
            Some(PactSlots {
                count: slots[index],
                level: index as u32 + 1,
            })
        });

    let spellcasting: Vec<_> = casters
        .iter()
        .filter(|(selection, _)| !is_pact_magic(selection))
        .collect();
    let spell_slots = match spellcasting.as_slice() {
        [] => [0; 9],
        [(selection, _)] => class_slots(selection, classes),
        several => {
            let caster_level: u32 = several
                .iter()
                .map(|(selection, spellcasting)| selection.level / spellcasting.level.max(1))
                .sum();
            match caster_level {
                0 => [0; 9],
                level => MULTICLASS_SLOTS[level.min(20) as usize - 1],
            }
        }
    };
    SpellSlots { spell_slots, pact }
}

fn maximum(slots: &SpellSlots, kind: SlotKind) -> u32 {
    match kind {
        SlotKind::Spell(level @ 1..=9) => slots.spell_slots[level as usize - 1],
        SlotKind::Spell(_) => 0,
        SlotKind::Pact => slots.pact.map_or(0, |pact| pact.count),
    }
}

fn expended_mut(expended: &mut ExpendedSlots, kind: SlotKind) -> &mut u32 {
    match kind {
        SlotKind::Spell(level) => &mut expended.spell_slots[level.clamp(1, 9) as usize - 1],
        SlotKind::Pact => &mut expended.pact_slots,
    }
}

pub fn remaining_slots(slots: &SpellSlots, expended: &ExpendedSlots, kind: SlotKind) -> u32 {
    let used = match kind {
        SlotKind::Spell(level @ 1..=9) => expended.spell_slots[level as usize - 1],
        SlotKind::Spell(_) => 0,
        SlotKind::Pact => expended.pact_slots,
    };
    maximum(slots, kind).saturating_sub(used)
}

pub fn expend_slot(
    expended: &mut ExpendedSlots,
    slots: &SpellSlots,
    kind: SlotKind,
) -> Result<(), SlotError> {
    if maximum(slots, kind) == 0 {
        return Err(SlotError::NoSuchSlot(kind));
    }
    if remaining_slots(slots, expended, kind) == 0 {
        return Err(SlotError::NoneLeft(kind));
    }
    *expended_mut(expended, kind) += 1;
    Ok(())
}

pub fn restore_slot(
    expended: &mut ExpendedSlots,
    slots: &SpellSlots,
    kind: SlotKind,
) -> Result<(), SlotError> {
    let max = maximum(slots, kind);
    if max == 0 {
        return Err(SlotError::NoSuchSlot(kind));
    }
    let used = expended_mut(expended, kind);
    if *used == 0 {
        return Err(SlotError::NoneExpended(kind));
    }
    *used = (*used - 1).min(max - 1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ClassCatalog;

    fn character(classes: &[(&str, u32)]) -> Character {
        Character {
            classes: classes
                .iter()
                .map(|&(class, level)| ClassSelection {
                    class: class.to_string(),
                    level,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    fn slots(classes: &[(&str, u32)]) -> SpellSlots {
        spell_slots(&character(classes), &ClassCatalog::load().unwrap())
    }

    #[test]
    fn single_class_uses_its_own_table() {
        assert_eq!(
            slots(&[("sorcerer", 13)]).spell_slots,
            [4, 3, 3, 3, 2, 1, 1, 0, 0]
        );
        assert_eq!(
            slots(&[("wizard", 1)]).spell_slots,
            [2, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(slots(&[("paladin", 1)]), SpellSlots::default());
        assert_eq!(
            slots(&[("paladin", 3)]).spell_slots,
            [3, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(slots(&[("fighter", 5)]), SpellSlots::default());
    }

    #[test]
    fn multiclass_adds_full_and_half_caster_levels() {
        assert_eq!(
            slots(&[("wizard", 3), ("cleric", 2)]).spell_slots,
            MULTICLASS_SLOTS[4]
        );
        assert_eq!(
            slots(&[("sorcerer", 3), ("paladin", 3)]).spell_slots,
            MULTICLASS_SLOTS[3]
        );
        assert_eq!(
            slots(&[("paladin", 3), ("ranger", 3)]).spell_slots,
            MULTICLASS_SLOTS[1]
        );
        assert_eq!(
            slots(&[("sorcerer", 5), ("fighter", 2)]).spell_slots,
            slots(&[("sorcerer", 5)]).spell_slots
        );
    }

    #[test]
    fn multiclass_table_matches_full_casters() {
        let classes = ClassCatalog::load().unwrap();
        for level in 1..=20 {
            let wizard = character(&[("wizard", level)]);
            assert_eq!(
                spell_slots(&wizard, &classes).spell_slots,
                MULTICLASS_SLOTS[level as usize - 1],
                "level {level}"
            );
        }
    }

    #[test]
    fn warlocks_have_pact_magic() {
        assert_eq!(
            slots(&[("warlock", 5)]),
            SpellSlots {
                spell_slots: [0; 9],
                pact: Some(PactSlots { count: 2, level: 3 })
            }
        );
        let both = slots(&[("warlock", 2), ("sorcerer", 3)]);
        assert_eq!(both.spell_slots, [4, 2, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(both.pact, Some(PactSlots { count: 2, level: 1 }));
    }

    #[test]
    fn attack_bonus_and_save_dc() {
        let classes = ClassCatalog::load().unwrap();
        let mut test_char = character(&[("sorcerer", 13), ("paladin", 1), ("fighter", 2)]);
        test_char.base_scores.cha = 20;
        test_char.base_scores.wis = 10;
        let casters = spellcasters(&test_char, &classes, &test_char.base_scores);
        assert_eq!(casters.len(), 1);
        assert_eq!(casters[0].ability, Ability::Cha);
        assert_eq!(
            (casters[0].attack_bonus, casters[0].save_dc),
            (5 + 5, 8 + 5 + 5)
        );
    }

    #[test]
    fn using_and_restoring_slots() {
        let slots = slots(&[("wizard", 3), ("warlock", 1)]);
        let mut expended = ExpendedSlots::default();
        let first = SlotKind::Spell(1);
        for _ in 0..4 {
            expend_slot(&mut expended, &slots, first).unwrap();
        }
        assert_eq!(
            expend_slot(&mut expended, &slots, first),
            Err(SlotError::NoneLeft(first))
        );
        assert_eq!(remaining_slots(&slots, &expended, first), 0);
        restore_slot(&mut expended, &slots, first).unwrap();
        assert_eq!(remaining_slots(&slots, &expended, first), 1);

        let third = SlotKind::Spell(3);
        assert_eq!(
            expend_slot(&mut expended, &slots, third),
            Err(SlotError::NoSuchSlot(third))
        );
        assert_eq!(
            restore_slot(&mut expended, &slots, SlotKind::Spell(2)),
            Err(SlotError::NoneExpended(SlotKind::Spell(2)))
        );
        assert_eq!(
            expend_slot(&mut expended, &slots, SlotKind::Spell(10)),
            Err(SlotError::NoSuchSlot(SlotKind::Spell(10)))
        );

        expend_slot(&mut expended, &slots, SlotKind::Pact).unwrap();
        assert_eq!(expended.pact_slots, 1);
        assert_eq!(
            expend_slot(&mut expended, &slots, SlotKind::Pact),
            Err(SlotError::NoneLeft(SlotKind::Pact))
        );
    }

    #[test]
    fn fewer_slots_after_a_change_never_go_negative() {
        let slots = slots(&[("wizard", 1)]);
        let mut expended = ExpendedSlots {
            spell_slots: [5, 0, 0, 0, 0, 0, 0, 0, 0],
            pact_slots: 0,
        };
        assert_eq!(remaining_slots(&slots, &expended, SlotKind::Spell(1)), 0);
        restore_slot(&mut expended, &slots, SlotKind::Spell(1)).unwrap();
        assert_eq!(remaining_slots(&slots, &expended, SlotKind::Spell(1)), 1);
    }
}
