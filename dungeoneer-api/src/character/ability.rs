use dungeoneer_types::character::ability::{Ability, AbilityScores};

pub fn modifier(score: i64) -> i64 {
    (score - 10).div_euclid(2)
}

pub fn ability_modifier(scores: &AbilityScores, ability: Ability) -> i64 {
    modifier(scores.get(ability))
}

pub fn add(a: &AbilityScores, b: &AbilityScores) -> AbilityScores {
    let mut total = *a;
    for ability in Ability::ALL {
        *total.get_mut(ability) += b.get(ability);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers() {
        assert_eq!(modifier(1), -5);
        assert_eq!(modifier(8), -1);
        assert_eq!(modifier(9), -1);
        assert_eq!(modifier(10), 0);
        assert_eq!(modifier(11), 0);
        assert_eq!(modifier(12), 1);
        assert_eq!(modifier(20), 5);
    }

    #[test]
    fn adds_every_ability() {
        let a = AbilityScores {
            str: 10,
            dex: 11,
            con: 12,
            int: 13,
            wis: 14,
            cha: 15,
        };
        let b = AbilityScores {
            con: 2,
            wis: 1,
            ..Default::default()
        };
        let total = add(&a, &b);
        assert_eq!(total.str, 10);
        assert_eq!(total.con, 14);
        assert_eq!(total.wis, 15);
        assert_eq!(ability_modifier(&total, Ability::Con), 2);
    }
}
