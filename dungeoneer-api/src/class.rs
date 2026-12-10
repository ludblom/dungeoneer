use serde::de::value::{Error, StrDeserializer};
use serde::Deserialize;

use dungeoneer_types::class::{Class, ClassSelection, ProficiencyOption};
use dungeoneer_types::skill::Skill;

use crate::catalog::ClassCatalog;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassError {
    UnknownClass(String),
    WrongNumberOfChoices { expected: usize, got: usize },
    InvalidChoice(Skill),
    DuplicateChoice(Skill),
}

/// The class from the catalog, or `UnknownClass` (e.g. homebrew).
pub fn selected_class<'a>(
    selection: &ClassSelection,
    classes: &'a ClassCatalog,
) -> Result<&'a Class, ClassError> {
    classes
        .class(&selection.class)
        .ok_or_else(|| ClassError::UnknownClass(selection.class.clone()))
}

/// The class name, or the index if the class is unknown.
pub fn class_name(selection: &ClassSelection, classes: &ClassCatalog) -> String {
    classes
        .class(&selection.class)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| selection.class.clone())
}

/// The chosen class skills, checked against the class's skill list:
/// the right number, no duplicates, only skills from the list.
pub fn class_skills(
    selection: &ClassSelection,
    classes: &ClassCatalog,
) -> Result<Vec<Skill>, ClassError> {
    let class = selected_class(selection, classes)?;
    let chosen = &selection.skill_choices;
    let (expected, options) = match skill_choice(class) {
        Some(choice) => (choice.choose, choice.options),
        None => (0, Vec::new()),
    };
    if chosen.len() != expected {
        return Err(ClassError::WrongNumberOfChoices {
            expected,
            got: chosen.len(),
        });
    }
    for (i, &skill) in chosen.iter().enumerate() {
        if chosen[..i].contains(&skill) {
            return Err(ClassError::DuplicateChoice(skill));
        }
        if !options.contains(&skill) {
            return Err(ClassError::InvalidChoice(skill));
        }
    }
    Ok(chosen.clone())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillChoice {
    pub choose: usize,
    pub options: Vec<Skill>,
}

pub fn skill_choice(class: &Class) -> Option<SkillChoice> {
    class.proficiency_choices.iter().find_map(|choice| {
        let options: Vec<Skill> = choice
            .from
            .options
            .iter()
            .filter_map(|option| match option {
                ProficiencyOption::Reference { item } => skill_from_index(&item.index),
                ProficiencyOption::Choice { .. } => None,
            })
            .collect();
        (!options.is_empty()).then_some(SkillChoice {
            choose: choice.choose,
            options,
        })
    })
}

fn skill_from_index(index: &str) -> Option<Skill> {
    let name = index.strip_prefix("skill-")?;
    Skill::deserialize(StrDeserializer::<Error>::new(name)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ClassCatalog;

    fn rogue(skill_choices: Vec<Skill>) -> ClassSelection {
        ClassSelection {
            class: "rogue".to_string(),
            level: 1,
            skill_choices,
        }
    }

    #[test]
    fn valid_skill_choices() {
        let classes = ClassCatalog::load().unwrap();
        let choices = vec![
            Skill::Stealth,
            Skill::Acrobatics,
            Skill::Deception,
            Skill::Perception,
        ];
        assert_eq!(class_skills(&rogue(choices.clone()), &classes), Ok(choices));
    }

    #[test]
    fn invalid_skill_choices() {
        let classes = ClassCatalog::load().unwrap();
        assert_eq!(
            class_skills(&rogue(vec![Skill::Stealth]), &classes),
            Err(ClassError::WrongNumberOfChoices {
                expected: 4,
                got: 1
            })
        );
        let not_rogue = vec![
            Skill::Stealth,
            Skill::Acrobatics,
            Skill::Deception,
            Skill::Arcana,
        ];
        assert_eq!(
            class_skills(&rogue(not_rogue), &classes),
            Err(ClassError::InvalidChoice(Skill::Arcana))
        );
        let twice = vec![
            Skill::Stealth,
            Skill::Acrobatics,
            Skill::Stealth,
            Skill::Perception,
        ];
        assert_eq!(
            class_skills(&rogue(twice), &classes),
            Err(ClassError::DuplicateChoice(Skill::Stealth))
        );
    }

    #[test]
    fn unknown_class() {
        let classes = ClassCatalog::load().unwrap();
        let mut homebrew = rogue(Vec::new());
        homebrew.class = "blood-hunter".to_string();
        assert_eq!(
            class_skills(&homebrew, &classes),
            Err(ClassError::UnknownClass("blood-hunter".to_string()))
        );
        assert_eq!(class_name(&homebrew, &classes), "blood-hunter");
    }

    #[test]
    fn reads_skill_indexes() {
        assert_eq!(skill_from_index("skill-arcana"), Some(Skill::Arcana));
        assert_eq!(
            skill_from_index("skill-sleight-of-hand"),
            Some(Skill::SleightOfHand)
        );
        assert_eq!(skill_from_index("bagpipes"), None);
        assert_eq!(skill_from_index("skill-juggling"), None);
    }

    #[test]
    fn rogue_chooses_four_skills() {
        let classes = ClassCatalog::load().unwrap();
        let choice = skill_choice(classes.class("rogue").unwrap()).unwrap();
        assert_eq!(choice.choose, 4);
        assert!(choice.options.contains(&Skill::Stealth));
        assert!(!choice.options.contains(&Skill::Arcana));
    }

    #[test]
    fn bard_skills_without_instruments() {
        let classes = ClassCatalog::load().unwrap();
        let choice = skill_choice(classes.class("bard").unwrap()).unwrap();
        assert_eq!(choice.choose, 3);
        assert_eq!(choice.options.len(), Skill::ALL.len());
    }

    #[test]
    fn every_class_has_a_skill_choice() {
        let classes = ClassCatalog::load().unwrap();
        for class in classes.all_classes() {
            assert!(skill_choice(class).is_some(), "{}", class.index);
        }
    }
}
