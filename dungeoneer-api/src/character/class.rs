use serde::de::value::{Error, StrDeserializer};
use serde::Deserialize;

use dungeoneer_types::character::ability::Ability;
use dungeoneer_types::character::class::{Class, ClassSelection, ProficiencyOption, Subclass};
use dungeoneer_types::character::skill::Skill;
use dungeoneer_types::character::Character;
use dungeoneer_types::srd::Choice;

use crate::catalog::ClassCatalog;
use crate::equipment::armor::UnarmoredDefense;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassError {
    NoClass,
    DuplicateClass(String),
    UnknownClass(String),
    UnknownSubclass(String),
    SubclassNotOfClass {
        subclass: String,
        class: String,
    },
    SubclassTooEarly {
        subclass: String,
        required_level: u32,
    },
    TooManyImprovements {
        allowed: usize,
        got: usize,
    },
    TooManyHitPointRolls {
        allowed: usize,
        got: usize,
    },
    InvalidHitPointRoll {
        roll: u32,
        die: u32,
    },
    WrongNumberOfChoices {
        expected: usize,
        got: usize,
    },
    InvalidChoice(Skill),
    DuplicateChoice(Skill),
}

pub fn class_selections(character: &Character) -> Result<&[ClassSelection], ClassError> {
    let selections = &character.classes;
    if selections.is_empty() {
        return Err(ClassError::NoClass);
    }
    for (i, selection) in selections.iter().enumerate() {
        if selections[..i].iter().any(|s| s.class == selection.class) {
            return Err(ClassError::DuplicateClass(selection.class.clone()));
        }
    }
    Ok(selections)
}

pub fn starting_class(character: &Character) -> Result<&ClassSelection, ClassError> {
    Ok(&class_selections(character)?[0])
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
    if let Some(required_level) = subclass_level(index, classes) {
        if selection.level < required_level {
            return Err(ClassError::SubclassTooEarly {
                subclass: index.clone(),
                required_level,
            });
        }
    }
    Ok(Some(subclass))
}

pub fn subclass_level(subclass: &str, classes: &ClassCatalog) -> Option<u32> {
    classes
        .subclass_levels(subclass)
        .iter()
        .map(|l| l.level)
        .min()
}

pub fn improvements_available(selection: &ClassSelection, classes: &ClassCatalog) -> usize {
    classes
        .class_levels(&selection.class)
        .iter()
        .filter(|l| l.level <= selection.level)
        .flat_map(|l| &l.features)
        .filter(|f| f.index.contains("ability-score-improvement"))
        .count()
}

pub fn class_improvements<'a>(
    selection: &'a ClassSelection,
    classes: &ClassCatalog,
) -> Result<&'a [[Ability; 2]], ClassError> {
    let allowed = improvements_available(selection, classes);
    let got = selection.ability_score_improvements.len();
    if got > allowed {
        return Err(ClassError::TooManyImprovements { allowed, got });
    }
    Ok(&selection.ability_score_improvements)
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

pub fn unarmored_defenses(
    selection: &ClassSelection,
    classes: &ClassCatalog,
) -> Vec<UnarmoredDefense> {
    let mut defenses = Vec::new();
    match selection.class.as_str() {
        "barbarian" => defenses.push(UnarmoredDefense {
            base: 10,
            extra_ability: Some(Ability::Con),
            allows_shield: true,
        }),
        "monk" => defenses.push(UnarmoredDefense {
            base: 10,
            extra_ability: Some(Ability::Wis),
            allows_shield: false,
        }),
        _ => {}
    }
    if let Ok(Some(subclass)) = selected_subclass(selection, classes) {
        if subclass.index == "draconic" {
            defenses.push(UnarmoredDefense {
                base: 13,
                extra_ability: None,
                allows_shield: true,
            });
        }
    }
    defenses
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
    starting: bool,
) -> Result<Vec<Skill>, ClassError> {
    let class = selected_class(selection, classes)?;
    let chosen = &selection.skill_choices;
    let choice = if starting {
        skill_choice(class)
    } else {
        multiclass_skill_choice(class)
    };
    let (expected, options) = match choice {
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
    skill_choice_from(&class.proficiency_choices)
}

pub fn multiclass_skill_choice(class: &Class) -> Option<SkillChoice> {
    skill_choice_from(&class.multi_classing.proficiency_choices)
}

fn skill_choice_from(choices: &[Choice<ProficiencyOption>]) -> Option<SkillChoice> {
    choices.iter().find_map(|choice| {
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
            ability_score_improvements: Vec::new(),
            hit_point_rolls: Vec::new(),
            spells: Default::default(),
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
        assert_eq!(
            class_skills(&rogue(choices.clone()), &classes, true),
            Ok(choices)
        );
    }

    #[test]
    fn invalid_skill_choices() {
        let classes = ClassCatalog::load().unwrap();
        assert_eq!(
            class_skills(&rogue(vec![Skill::Stealth]), &classes, true),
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
            class_skills(&rogue(not_rogue), &classes, true),
            Err(ClassError::InvalidChoice(Skill::Arcana))
        );
        let twice = vec![
            Skill::Stealth,
            Skill::Acrobatics,
            Skill::Stealth,
            Skill::Perception,
        ];
        assert_eq!(
            class_skills(&rogue(twice), &classes, true),
            Err(ClassError::DuplicateChoice(Skill::Stealth))
        );
    }

    #[test]
    fn unknown_class() {
        let classes = ClassCatalog::load().unwrap();
        let mut homebrew = rogue(Vec::new());
        homebrew.class = "blood-hunter".to_string();
        assert_eq!(
            class_skills(&homebrew, &classes, true),
            Err(ClassError::UnknownClass("blood-hunter".to_string()))
        );
        assert_eq!(class_name(&homebrew, &classes), "blood-hunter");
    }

    #[test]
    fn unarmored_defense_from_class_and_subclass() {
        let classes = ClassCatalog::load().unwrap();
        let defenses = |class: &str, subclass: Option<&str>| {
            let selection = ClassSelection {
                class: class.to_string(),
                subclass: subclass.map(str::to_string),
                level: 1,
                skill_choices: Vec::new(),
                ability_score_improvements: Vec::new(),
                hit_point_rolls: Vec::new(),
                spells: Default::default(),
            };
            unarmored_defenses(&selection, &classes)
                .iter()
                .map(|d| (d.base, d.extra_ability, d.allows_shield))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            defenses("barbarian", None),
            [(10, Some(Ability::Con), true)]
        );
        assert_eq!(defenses("monk", None), [(10, Some(Ability::Wis), false)]);
        assert_eq!(defenses("sorcerer", Some("draconic")), [(13, None, true)]);
        assert!(defenses("sorcerer", None).is_empty());
        assert!(defenses("rogue", Some("draconic")).is_empty());
        assert!(defenses("wizard", None).is_empty());
    }

    #[test]
    fn subclass_needs_its_level() {
        let classes = ClassCatalog::load().unwrap();
        let mut rogue = rogue(Vec::new());
        rogue.subclass = Some("thief".to_string());
        rogue.level = 2;
        assert_eq!(
            selected_subclass(&rogue, &classes).unwrap_err(),
            ClassError::SubclassTooEarly {
                subclass: "thief".to_string(),
                required_level: 3
            }
        );
        assert_eq!(subclass_level("draconic", &classes), Some(1));
        assert_eq!(subclass_level("evocation", &classes), Some(2));
    }

    #[test]
    fn improvements_follow_the_class_levels() {
        let classes = ClassCatalog::load().unwrap();
        let mut rogue = rogue(Vec::new());
        let available = |rogue: &ClassSelection| improvements_available(rogue, &classes);
        assert_eq!(available(&rogue), 0);
        rogue.level = 4;
        assert_eq!(available(&rogue), 1);
        rogue.level = 10;
        assert_eq!(available(&rogue), 3);
        rogue.level = 20;
        assert_eq!(available(&rogue), 6);
        rogue.class = "sorcerer".to_string();
        assert_eq!(available(&rogue), 5);
        rogue.level = 13;
        assert_eq!(available(&rogue), 3);
    }

    #[test]
    fn too_many_improvements() {
        let classes = ClassCatalog::load().unwrap();
        let mut rogue = rogue(Vec::new());
        rogue.level = 4;
        rogue.ability_score_improvements = vec![[Ability::Dex, Ability::Dex]];
        assert_eq!(class_improvements(&rogue, &classes).unwrap().len(), 1);
        rogue
            .ability_score_improvements
            .push([Ability::Con, Ability::Wis]);
        assert_eq!(
            class_improvements(&rogue, &classes),
            Err(ClassError::TooManyImprovements { allowed: 1, got: 2 })
        );
    }

    #[test]
    fn subclass_must_belong_to_the_class() {
        let classes = ClassCatalog::load().unwrap();
        let mut rogue = rogue(Vec::new());
        rogue.level = 3;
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
    fn multiclassing_gives_fewer_skills() {
        let classes = ClassCatalog::load().unwrap();
        let choose =
            |class: &str| multiclass_skill_choice(classes.class(class).unwrap()).map(|c| c.choose);
        assert_eq!(choose("bard"), Some(1));
        assert_eq!(choose("rogue"), Some(1));
        assert_eq!(choose("ranger"), Some(1));
        for class in ["fighter", "wizard", "sorcerer", "cleric"] {
            assert_eq!(choose(class), None, "{class}");
        }

        let mut rogue = rogue(vec![Skill::Stealth]);
        assert_eq!(
            class_skills(&rogue, &classes, false),
            Ok(vec![Skill::Stealth])
        );
        rogue.skill_choices = vec![Skill::Arcana];
        assert_eq!(
            class_skills(&rogue, &classes, false),
            Err(ClassError::InvalidChoice(Skill::Arcana))
        );
        let wizard = ClassSelection {
            class: "wizard".to_string(),
            level: 1,
            skill_choices: vec![Skill::Arcana],
            ..Default::default()
        };
        assert_eq!(
            class_skills(&wizard, &classes, false),
            Err(ClassError::WrongNumberOfChoices {
                expected: 0,
                got: 1
            })
        );
    }

    #[test]
    fn classes_must_exist_and_be_different() {
        let mut character = Character::default();
        assert_eq!(class_selections(&character), Err(ClassError::NoClass));
        character.classes = vec![rogue(Vec::new()), rogue(Vec::new())];
        assert_eq!(
            class_selections(&character),
            Err(ClassError::DuplicateClass("rogue".to_string()))
        );
        character.classes[1].class = "wizard".to_string();
        assert_eq!(starting_class(&character).unwrap().class, "rogue");
    }

    #[test]
    fn every_class_has_a_skill_choice() {
        let classes = ClassCatalog::load().unwrap();
        for class in classes.all_classes() {
            assert!(skill_choice(class).is_some(), "{}", class.index);
        }
    }
}
