use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::equipment::armor::ArmorStats;

use crate::character::ability::ability_modifier;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnarmoredDefense {
    pub base: i64,
    pub extra_ability: Option<Ability>,
    pub allows_shield: bool,
}

pub fn armor_class(body: Option<&ArmorStats>, shield: Option<&ArmorStats>, dex_mod: i64) -> i64 {
    let body_ac = match body {
        None => 10 + dex_mod,
        Some(a) => {
            let ac = &a.armor_class;
            let dex = match (ac.dex_bonus, ac.max_bonus) {
                (false, _) => 0,
                (true, None) => dex_mod,
                (true, Some(max)) => dex_mod.min(max as i64),
            };
            ac.base as i64 + dex
        }
    };
    body_ac + shield_bonus(shield)
}

pub fn unarmored_armor_class(
    defense: &UnarmoredDefense,
    shield: Option<&ArmorStats>,
    scores: &AbilityScores,
) -> Option<i64> {
    if shield.is_some() && !defense.allows_shield {
        return None;
    }
    let extra = defense
        .extra_ability
        .map_or(0, |ability| ability_modifier(scores, ability));
    Some(defense.base + ability_modifier(scores, Ability::Dex) + extra + shield_bonus(shield))
}

fn shield_bonus(shield: Option<&ArmorStats>) -> i64 {
    shield.map_or(0, |s| s.armor_class.base as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeoneer_types::equipment::armor::{ArmorCategory, ArmorClass};

    fn shield() -> ArmorStats {
        ArmorStats {
            armor_category: ArmorCategory::Shield,
            armor_class: ArmorClass {
                base: 2,
                dex_bonus: false,
                max_bonus: None,
            },
            str_minimum: 0,
            stealth_disadvantage: false,
        }
    }

    fn scores() -> AbilityScores {
        AbilityScores {
            str: 10,
            dex: 14,
            con: 16,
            int: 10,
            wis: 12,
            cha: 10,
        }
    }

    #[test]
    fn fixed_base_plus_dex() {
        let draconic = UnarmoredDefense {
            base: 13,
            extra_ability: None,
            allows_shield: true,
        };
        assert_eq!(unarmored_armor_class(&draconic, None, &scores()), Some(15));
        assert_eq!(
            unarmored_armor_class(&draconic, Some(&shield()), &scores()),
            Some(17)
        );
    }

    #[test]
    fn extra_ability_and_no_shield() {
        let monk = UnarmoredDefense {
            base: 10,
            extra_ability: Some(Ability::Wis),
            allows_shield: false,
        };
        assert_eq!(unarmored_armor_class(&monk, None, &scores()), Some(13));
        assert_eq!(
            unarmored_armor_class(&monk, Some(&shield()), &scores()),
            None
        );
    }
}
