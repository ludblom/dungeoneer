use serde::de::value::{Error, StrDeserializer};
use serde::Deserialize;

use dungeoneer_types::character::class::{Class, ClassSelection, ProficiencyOption, Subclass};
use dungeoneer_types::character::skill::Skill;

use crate::catalog::ClassCatalog;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassError {
    UnknownClass(String),
    UnknownSubclass(String),
    SubclassNotOfClass { subclass: String, class: String },
    WrongNumberOfChoices { expected: usize, got: usize },
    InvalidChoice(Skill),
    DuplicateChoice(Skill),
}

pub fn selected_class<'a>(
    selection: &ClassSelection,
    classes: &'a ClassCatalog,
) -> Result<&'a Class, ClassError> {
    classes
        .class(&selection.class)
        .ok_or_else(|| ClassError::UnknownClass(selection.class.clone()))
}

pub fn selected_subclass<'a>(
    selection: &ClassSelection,
    classes: &'a ClassCatalog,
) -> Result<Option<&'a Subclass>, ClassError> {
    let Some(index) = &selection.subclass else {
        return Ok(None);
    };
    let class = selected_class(selection, classes)?;
    let subclass = classes
        .subclass(index)
        .ok_or_else(|| ClassError::UnknownSubclass(index.clone()))?;
    if subclass.class.index != class.index {
        return Err(ClassError::SubclassNotOfClass {
            subclass: index.clone(),
            class: class.index.clone(),
        });
    }
    Ok(Some(subclass))
}

pub fn subclass_name(selection: &ClassSelection, classes: &ClassCatalog) -> Option<String> {
    let index = selection.subclass.as_ref()?;
    Some(
        classes
            .subclass(index)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| index.clone()),
    )
}

pub fn class_name(selection: &ClassSelection, classes: &ClassCatalog) -> String {
    classes
        .class(&selection.class)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| selection.class.clone())
}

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
            subclass: None,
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
    fn subclass_must_belong_to_the_class() {
        let classes = ClassCatalog::load().unwrap();
        let mut rogue = rogue(Vec::new());
        assert!(selected_subclass(&rogue, &classes).unwrap().is_none());
        assert_eq!(subclass_name(&rogue, &classes), None);

        rogue.subclass = Some("thief".to_string());
        assert_eq!(
            selected_subclass(&rogue, &classes).unwrap().unwrap().index,
            "thief"
        );
        assert_eq!(subclass_name(&rogue, &classes).as_deref(), Some("Thief"));

        rogue.subclass = Some("draconic".to_string());
        assert_eq!(
            selected_subclass(&rogue, &classes).unwrap_err(),
            ClassError::SubclassNotOfClass {
                subclass: "draconic".to_string(),
                class: "rogue".to_string()
            }
        );

        rogue.subclass = Some("assassin".to_string());
        assert_eq!(
            selected_subclass(&rogue, &classes).unwrap_err(),
            ClassError::UnknownSubclass("assassin".to_string())
        );
        assert_eq!(subclass_name(&rogue, &classes).as_deref(), Some("assassin"));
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
