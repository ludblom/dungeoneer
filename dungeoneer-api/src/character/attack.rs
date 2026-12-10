use dungeoneer_types::character::ability::{Ability, AbilityScores};
use dungeoneer_types::character::Character;
use dungeoneer_types::equipment::item::Item;
use dungeoneer_types::equipment::weapons::{
    Damage, Range, WeaponCategory, WeaponRange, WeaponStats,
};

use crate::catalog::{ClassCatalog, ItemCatalog, RaceCatalog};
use crate::character::ability::ability_modifier;
use crate::character::class::selected_class;
use crate::character::inventory::is_active;
use crate::character::race::racial_traits;
use crate::character::{character_level, proficiency_bonus};
use crate::equipment::weapons::{magic_weapon_bonus, resolve_weapon, WeaponError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attack {
    pub name: String,
    pub item: Option<String>,
    pub base_weapon: Option<String>,
    pub ability: Ability,
    pub proficient: bool,
    pub magic_bonus: i64,
    pub reach: Option<u32>,
    pub range: Option<Range>,
    pub to_hit: i64,
    pub damage: Option<AttackDamage>,
    pub two_handed_damage: Option<AttackDamage>,
    pub properties: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackDamage {
    pub dice: Option<String>,
    pub bonus: i64,
    pub damage_type: String,
}

pub fn weapon_proficiencies(
    character: &Character,
    races: &RaceCatalog,
    classes: &ClassCatalog,
) -> Vec<String> {
    let mut proficiencies: Vec<String> = Vec::new();
    for (i, selection) in character.classes.iter().enumerate() {
        let Ok(class) = selected_class(selection, classes) else {
            continue;
        };
        let refs = if i == 0 {
            &class.proficiencies
        } else {
            &class.multi_classing.proficiencies
        };
        proficiencies.extend(refs.iter().map(|p| p.index.clone()));
    }
    for racial in racial_traits(&character.race, races) {
        proficiencies.extend(racial.proficiencies.iter().map(|p| p.index.clone()));
    }
    proficiencies.sort();
    proficiencies.dedup();
    proficiencies
}

pub fn is_proficient(weapon: &Item, stats: &WeaponStats, proficiencies: &[String]) -> bool {
    let category = match stats.weapon_category {
        WeaponCategory::Simple => "simple-weapons",
        WeaponCategory::Martial => "martial-weapons",
    };
    let own = match weapon.base.index.as_str() {
        "crossbow-light" => "crossbows-light".to_string(),
        "crossbow-hand" => "hand-crossbows".to_string(),
        index => format!("{index}s"),
    };
    proficiencies.iter().any(|p| p == category || *p == own)
}

pub fn attacks(
    character: &Character,
    items: &ItemCatalog,
    races: &RaceCatalog,
    classes: &ClassCatalog,
    scores: &AbilityScores,
) -> Vec<Result<Attack, WeaponError>> {
    let proficiencies = weapon_proficiencies(character, races, classes);
    let proficiency = proficiency_bonus(character_level(character));
    let mut attacks: Vec<Result<Attack, WeaponError>> = character
        .inventory
        .entries
        .iter()
        .filter(|entry| entry.equipped)
        .filter_map(|entry| {
            let weapon = match resolve_weapon(entry, items) {
                Err(WeaponError::NotAWeapon(_)) => return None,
                Err(e) => return Some(Err(e)),
                Ok(weapon) => weapon,
            };
            let stats = weapon.weapon()?;
            let item = items.get(&entry.item)?;
            let magic_bonus = if is_active(entry, items) {
                magic_weapon_bonus(&entry.item)
            } else {
                0
            };
            let proficient = is_proficient(weapon, stats, &proficiencies);
            Some(Ok(weapon_attack(
                item,
                weapon,
                stats,
                scores,
                if proficient { proficiency } else { 0 },
                magic_bonus,
            )))
        })
        .collect();
    attacks.push(Ok(unarmed_strike(scores, proficiency)));
    attacks
}

fn weapon_attack(
    item: &Item,
    weapon: &Item,
    stats: &WeaponStats,
    scores: &AbilityScores,
    proficiency: i64,
    magic_bonus: i64,
) -> Attack {
    let dex_is_better =
        ability_modifier(scores, Ability::Dex) > ability_modifier(scores, Ability::Str);
    let uses_dex = stats.weapon_range == WeaponRange::Ranged
        || (stats.has_property("finesse") && dex_is_better);
    let ability = if uses_dex { Ability::Dex } else { Ability::Str };
    let modifier = ability_modifier(scores, ability);
    let damage = |damage: &Damage| AttackDamage {
        dice: Some(damage.damage_dice.clone()),
        bonus: modifier + magic_bonus,
        damage_type: damage.damage_type.name.clone(),
    };
    let melee = stats.weapon_range == WeaponRange::Melee;
    Attack {
        name: item.base.name.clone(),
        item: Some(item.base.index.clone()),
        base_weapon: (item.base.index != weapon.base.index).then(|| weapon.base.name.clone()),
        ability,
        proficient: proficiency > 0,
        magic_bonus,
        reach: melee.then_some(if stats.has_property("reach") { 10 } else { 5 }),
        range: if melee {
            stats.throw_range
        } else {
            Some(stats.range)
        },
        to_hit: modifier + proficiency + magic_bonus,
        damage: stats.damage.as_ref().map(damage),
        two_handed_damage: stats.two_handed_damage.as_ref().map(damage),
        properties: stats.properties.iter().map(|p| p.name.clone()).collect(),
    }
}

fn unarmed_strike(scores: &AbilityScores, proficiency: i64) -> Attack {
    let modifier = ability_modifier(scores, Ability::Str);
    Attack {
        name: "Unarmed Strike".to_string(),
        item: None,
        base_weapon: None,
        ability: Ability::Str,
        proficient: true,
        magic_bonus: 0,
        reach: Some(5),
        range: None,
        to_hit: modifier + proficiency,
        damage: Some(AttackDamage {
            dice: None,
            bonus: 1 + modifier,
            damage_type: "Bludgeoning".to_string(),
        }),
        two_handed_damage: None,
        properties: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Catalog;
    use crate::character::inventory::{add_item, set_attuned, set_base_item, set_equipped};
    use dungeoneer_types::character::class::ClassSelection;
    use dungeoneer_types::character::race::RaceSelection;

    fn character(race: &str, subrace: Option<&str>, class: &str, level: u32) -> Character {
        Character {
            race: RaceSelection {
                race: race.to_string(),
                subrace: subrace.map(str::to_string),
                ..Default::default()
            },
            classes: vec![ClassSelection {
                class: class.to_string(),
                level,
                ..Default::default()
            }],
            base_scores: AbilityScores {
                str: 14,
                dex: 16,
                con: 10,
                int: 10,
                wis: 10,
                cha: 10,
            },
            ..Default::default()
        }
    }

    fn wield(character: &mut Character, catalog: &Catalog, index: &str) {
        add_item(&mut character.inventory, &catalog.items, index, 1).unwrap();
        set_equipped(&mut character.inventory, &catalog.items, index, true).unwrap();
    }

    fn all(character: &Character, catalog: &Catalog) -> Vec<Result<Attack, WeaponError>> {
        attacks(
            character,
            &catalog.items,
            &catalog.races,
            &catalog.classes,
            &character.base_scores,
        )
    }

    fn attack(character: &Character, catalog: &Catalog, name: &str) -> Attack {
        all(character, catalog)
            .into_iter()
            .flatten()
            .find(|a| a.name == name)
            .unwrap()
    }

    #[test]
    fn everyone_has_an_unarmed_strike() {
        let catalog = Catalog::load().unwrap();
        let wizard = character("human", None, "wizard", 1);
        let attacks = all(&wizard, &catalog);
        assert_eq!(attacks.len(), 1);
        let unarmed = attacks[0].clone().unwrap();
        assert_eq!(unarmed.to_hit, 2 + 2);
        assert_eq!(unarmed.damage.unwrap().bonus, 1 + 2);
    }

    #[test]
    fn only_equipped_weapons_are_attacks() {
        let catalog = Catalog::load().unwrap();
        let mut fighter = character("human", None, "fighter", 1);
        add_item(&mut fighter.inventory, &catalog.items, "longsword", 1).unwrap();
        assert_eq!(all(&fighter, &catalog).len(), 1);
        set_equipped(&mut fighter.inventory, &catalog.items, "longsword", true).unwrap();
        assert_eq!(all(&fighter, &catalog).len(), 2);
    }

    #[test]
    fn strength_dexterity_and_finesse() {
        let catalog = Catalog::load().unwrap();
        let mut fighter = character("human", None, "fighter", 5);
        for index in ["longsword", "rapier", "longbow", "spear"] {
            wield(&mut fighter, &catalog, index);
        }
        let longsword = attack(&fighter, &catalog, "Longsword");
        assert_eq!((longsword.ability, longsword.to_hit), (Ability::Str, 2 + 3));
        assert_eq!(longsword.reach, Some(5));
        assert_eq!(longsword.range, None);
        let damage = longsword.damage.unwrap();
        assert_eq!((damage.dice.as_deref(), damage.bonus), (Some("1d8"), 2));
        assert_eq!(damage.damage_type, "Slashing");
        assert_eq!(
            longsword.two_handed_damage.unwrap().dice.as_deref(),
            Some("1d10")
        );

        let rapier = attack(&fighter, &catalog, "Rapier");
        assert_eq!((rapier.ability, rapier.to_hit), (Ability::Dex, 3 + 3));

        let longbow = attack(&fighter, &catalog, "Longbow");
        assert_eq!((longbow.ability, longbow.reach), (Ability::Dex, None));
        assert_eq!(
            longbow.range.map(|r| (r.normal, r.long)),
            Some((150, Some(600)))
        );

        let spear = attack(&fighter, &catalog, "Spear");
        assert_eq!(spear.reach, Some(5));
        assert_eq!(spear.range.map(|r| r.normal), Some(20));
    }

    #[test]
    fn proficiency_from_class_multiclass_and_race() {
        let catalog = Catalog::load().unwrap();
        let mut wizard = character("human", None, "wizard", 1);
        wield(&mut wizard, &catalog, "dagger");
        wield(&mut wizard, &catalog, "longsword");
        assert!(attack(&wizard, &catalog, "Dagger").proficient);
        let longsword = attack(&wizard, &catalog, "Longsword");
        assert!(!longsword.proficient);
        assert_eq!(longsword.to_hit, 2);

        let mut elf = wizard.clone();
        elf.race.race = "elf".to_string();
        elf.race.subrace = Some("high-elf".to_string());
        assert!(attack(&elf, &catalog, "Longsword").proficient);

        wizard.classes.push(ClassSelection {
            class: "fighter".to_string(),
            level: 1,
            ..Default::default()
        });
        assert!(attack(&wizard, &catalog, "Longsword").proficient);

        let profs = weapon_proficiencies(&wizard, &catalog.races, &catalog.classes);
        assert!(profs.contains(&"martial-weapons".to_string()));
        assert!(!profs.contains(&"heavy-armor".to_string()));
    }

    #[test]
    fn crossbows_have_odd_proficiency_names() {
        let catalog = Catalog::load().unwrap();
        let mut wizard = character("human", None, "wizard", 1);
        wield(&mut wizard, &catalog, "crossbow-light");
        assert!(attack(&wizard, &catalog, "Crossbow, light").proficient);
        let mut rogue = character("human", None, "rogue", 1);
        wield(&mut rogue, &catalog, "crossbow-hand");
        assert!(attack(&rogue, &catalog, "Crossbow, hand").proficient);
    }

    #[test]
    fn magic_weapons_use_their_base() {
        let catalog = Catalog::load().unwrap();
        let mut sorcerer = character("human", None, "sorcerer", 1);
        wield(&mut sorcerer, &catalog, "staff-of-fire");
        let staff = attack(&sorcerer, &catalog, "Staff of Fire");
        assert_eq!(staff.base_weapon.as_deref(), Some("Quarterstaff"));
        assert!(staff.proficient);
        assert_eq!(staff.damage.unwrap().dice.as_deref(), Some("1d6"));

        let mut fighter = character("human", None, "fighter", 1);
        wield(&mut fighter, &catalog, "weapon-2");
        assert_eq!(
            all(&fighter, &catalog)[0],
            Err(WeaponError::NeedsBaseWeapon("weapon-2".to_string()))
        );
        set_base_item(
            &mut fighter.inventory,
            &catalog.items,
            "weapon-2",
            "longsword",
        )
        .unwrap();
        let sword = attack(&fighter, &catalog, "Weapon, +2");
        assert_eq!(sword.magic_bonus, 2);
        assert_eq!(sword.to_hit, 2 + 2 + 2);
        assert_eq!(sword.damage.unwrap().bonus, 2 + 2);
    }

    #[test]
    fn magic_bonus_needs_attunement_when_required() {
        let catalog = Catalog::load().unwrap();
        let mut fighter = character("human", None, "fighter", 1);
        wield(&mut fighter, &catalog, "holy-avenger");
        set_base_item(
            &mut fighter.inventory,
            &catalog.items,
            "holy-avenger",
            "longsword",
        )
        .unwrap();
        assert_eq!(attack(&fighter, &catalog, "Holy Avenger").magic_bonus, 0);
        set_attuned(&mut fighter.inventory, &catalog.items, "holy-avenger", true).unwrap();
        assert_eq!(attack(&fighter, &catalog, "Holy Avenger").magic_bonus, 3);
    }
}
