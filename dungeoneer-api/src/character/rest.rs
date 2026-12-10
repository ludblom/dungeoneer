use dungeoneer_types::character::hit_points::HitPoints;
use dungeoneer_types::character::spellcasting::ExpendedSlots;
use dungeoneer_types::character::Character;

pub fn short_rest(character: &mut Character) {
    character.expended_slots.pact_slots = 0;
}

pub fn long_rest(character: &mut Character) {
    character.hit_points = HitPoints::default();
    character.expended_slots = ExpendedSlots::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tired() -> Character {
        Character {
            hit_points: HitPoints {
                damage_taken: 12,
                temporary: 4,
            },
            expended_slots: ExpendedSlots {
                spell_slots: [2, 1, 0, 0, 0, 0, 0, 0, 0],
                pact_slots: 2,
            },
            ..Default::default()
        }
    }

    #[test]
    fn short_rest_restores_pact_slots_only() {
        let mut character = tired();
        short_rest(&mut character);
        assert_eq!(character.expended_slots.pact_slots, 0);
        assert_eq!(character.expended_slots.spell_slots[0], 2);
        assert_eq!(character.hit_points.damage_taken, 12);
    }

    #[test]
    fn long_rest_restores_everything() {
        let mut character = tired();
        long_rest(&mut character);
        assert_eq!(character.hit_points, HitPoints::default());
        assert_eq!(character.expended_slots, ExpendedSlots::default());
    }
}
