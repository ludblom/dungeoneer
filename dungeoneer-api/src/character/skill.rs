use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::skill::Skill;
use dungeoneer_types::character::Character;
use dungeoneer_types::character::Proficiencies;

use crate::character::ability::ability_modifier;
use crate::character::{character_level, proficiency_bonus};

pub fn skill_ability(skill: Skill) -> Ability {
    match skill {
        Skill::Athletics => Ability::Str,
        Skill::Acrobatics | Skill::SleightOfHand | Skill::Stealth => Ability::Dex,
        Skill::Arcana | Skill::History | Skill::Investigation | Skill::Nature | Skill::Religion => {
            Ability::Int
        }
        Skill::AnimalHandling
        | Skill::Insight
        | Skill::Medicine
        | Skill::Perception
        | Skill::Survival => Ability::Wis,
        Skill::Deception | Skill::Intimidation | Skill::Performance | Skill::Persuasion => {
            Ability::Cha
        }
    }
}

pub fn skill_modifier(
    character: &Character,
    proficiencies: &Proficiencies,
    scores: &AbilityScores,
    skill: Skill,
) -> i64 {
    let bonus = if proficiencies.skills.contains(&skill) {
        proficiency_bonus(character_level(character))
    } else {
        0
    };
    ability_modifier(scores, skill_ability(skill)) + bonus
}

pub fn passive_score(
    character: &Character,
    proficiencies: &Proficiencies,
    scores: &AbilityScores,
    skill: Skill,
) -> i64 {
    10 + skill_modifier(character, proficiencies, scores, skill)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeoneer_types::character::class::ClassSelection;

    fn scores() -> AbilityScores {
        AbilityScores {
            str: 15,
            dex: 13,
            con: 16,
            int: 8,
            wis: 13,
            cha: 10,
        }
    }

    #[test]
    fn every_ability_has_skills_except_con() {
        for ability in Ability::ALL {
            let count = Skill::ALL
                .iter()
                .filter(|&&s| skill_ability(s) == ability)
                .count();
            let expected = match ability {
                Ability::Str => 1,
                Ability::Dex => 3,
                Ability::Con => 0,
                Ability::Int => 5,
                Ability::Wis => 5,
                Ability::Cha => 4,
            };
            assert_eq!(count, expected, "{ability:?}");
        }
    }

    fn character() -> Character {
        let mut character = Character::default();
        character.classes.push(ClassSelection {
            level: 1,
            ..Default::default()
        });
        character
    }

    fn proficiencies() -> Proficiencies {
        Proficiencies {
            skills: vec![Skill::Athletics, Skill::Perception],
            ..Default::default()
        }
    }

    #[test]
    fn modifiers_follow_the_ability() {
        let (c, p) = (character(), proficiencies());
        assert_eq!(skill_modifier(&c, &p, &scores(), Skill::Arcana), -1);
        assert_eq!(skill_modifier(&c, &p, &scores(), Skill::Persuasion), 0);
    }

    #[test]
    fn proficient_skills_add_the_bonus() {
        let (mut c, p) = (character(), proficiencies());
        assert_eq!(skill_modifier(&c, &p, &scores(), Skill::Athletics), 2 + 2);
        c.classes[0].level = 5;
        assert_eq!(skill_modifier(&c, &p, &scores(), Skill::Athletics), 2 + 3);
    }

    #[test]
    fn passive_scores() {
        let (c, p) = (character(), proficiencies());
        assert_eq!(
            passive_score(&c, &p, &scores(), Skill::Perception),
            10 + 1 + 2
        );
        assert_eq!(passive_score(&c, &p, &scores(), Skill::Investigation), 9);
        assert_eq!(passive_score(&c, &p, &scores(), Skill::Insight), 11);
    }
}
