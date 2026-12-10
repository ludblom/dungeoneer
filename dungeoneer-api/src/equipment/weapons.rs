use dungeoneer_types::character::inventory::InventoryEntry;
use dungeoneer_types::equipment::item::Item;

use crate::catalog::ItemCatalog;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseWeapon {
    Fixed(&'static str),
    OneOf(&'static [&'static str]),
    Any,
}

const SWORDS: &[&str] = &[
    "greatsword",
    "longsword",
    "rapier",
    "scimitar",
    "shortsword",
];
const SLASHING_SWORDS: &[&str] = &["greatsword", "longsword", "scimitar"];
const AXES: &[&str] = &["battleaxe", "greataxe", "handaxe"];
const AXES_AND_SWORDS: &[&str] = &[
    "battleaxe",
    "greataxe",
    "handaxe",
    "greatsword",
    "longsword",
    "rapier",
    "scimitar",
    "shortsword",
];

pub fn base_weapon(item: &Item) -> Option<BaseWeapon> {
    let magic = item.magic()?;
    match magic.equipment_category.index.as_str() {
        "staff" => return Some(BaseWeapon::Fixed("quarterstaff")),
        "weapon" => {}
        _ => return None,
    }
    Some(match item.base.index.as_str() {
        "dagger-of-venom" => BaseWeapon::Fixed("dagger"),
        "dwarven-thrower" => BaseWeapon::Fixed("warhammer"),
        "hammer-of-thunderbolts" => BaseWeapon::Fixed("maul"),
        "javelin-of-lightning" => BaseWeapon::Fixed("javelin"),
        "mace-of-disruption" | "mace-of-smiting" | "mace-of-terror" => BaseWeapon::Fixed("mace"),
        "oathbow" => BaseWeapon::Fixed("longbow"),
        "scimitar-of-speed" => BaseWeapon::Fixed("scimitar"),
        "sun-blade" => BaseWeapon::Fixed("longsword"),
        "trident-of-fish-command" => BaseWeapon::Fixed("trident"),
        "berserker-axe" => BaseWeapon::OneOf(AXES),
        "giant-slayer" => BaseWeapon::OneOf(AXES_AND_SWORDS),
        "sword-of-sharpness" | "vorpal-sword" => BaseWeapon::OneOf(SLASHING_SWORDS),
        "dancing-sword"
        | "defender"
        | "dragon-slayer"
        | "flame-tongue"
        | "frost-brand"
        | "holy-avenger"
        | "luck-blade"
        | "nine-lives-stealer"
        | "sword-of-life-stealing"
        | "sword-of-wounding" => BaseWeapon::OneOf(SWORDS),
        _ => BaseWeapon::Any,
    })
}

pub fn base_weapon_choices<'a>(item: &Item, items: &'a ItemCatalog) -> Vec<&'a Item> {
    let mut choices: Vec<&Item> = match base_weapon(item) {
        None => Vec::new(),
        Some(BaseWeapon::Fixed(index)) => items.get(index).into_iter().collect(),
        Some(BaseWeapon::OneOf(indexes)) => indexes.iter().filter_map(|i| items.get(i)).collect(),
        Some(BaseWeapon::Any) => items.all().filter(|i| i.weapon().is_some()).collect(),
    };
    choices.sort_by(|a, b| a.base.name.cmp(&b.base.name));
    choices
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WeaponError {
    UnknownItem(String),
    NotAWeapon(String),
    NeedsBaseWeapon(String),
    InvalidBaseWeapon { item: String, base: String },
}

pub fn resolve_weapon<'a>(
    entry: &InventoryEntry,
    items: &'a ItemCatalog,
) -> Result<&'a Item, WeaponError> {
    let index = &entry.item;
    let item = items
        .get(index)
        .ok_or_else(|| WeaponError::UnknownItem(index.clone()))?;
    if item.weapon().is_some() {
        return Ok(item);
    }
    let invalid = |base: &str| WeaponError::InvalidBaseWeapon {
        item: index.clone(),
        base: base.to_string(),
    };
    match base_weapon(item) {
        None => Err(WeaponError::NotAWeapon(index.clone())),
        Some(BaseWeapon::Fixed(base)) => items.get(base).ok_or_else(|| invalid(base)),
        Some(_) => {
            let base = entry
                .base_item
                .as_deref()
                .ok_or_else(|| WeaponError::NeedsBaseWeapon(index.clone()))?;
            base_weapon_choices(item, items)
                .into_iter()
                .find(|choice| choice.base.index == base)
                .ok_or_else(|| invalid(base))
        }
    }
}

pub fn magic_weapon_bonus(index: &str) -> i64 {
    match index {
        "weapon-1"
        | "dagger-of-venom"
        | "dragon-slayer"
        | "giant-slayer"
        | "hammer-of-thunderbolts"
        | "luck-blade"
        | "mace-of-smiting" => 1,
        "weapon-2"
        | "nine-lives-stealer"
        | "scimitar-of-speed"
        | "staff-of-power"
        | "staff-of-the-magi"
        | "staff-of-the-woodlands"
        | "staff-of-thunder-and-lightning"
        | "sun-blade" => 2,
        "weapon-3" | "defender" | "dwarven-thrower" | "holy-avenger" | "staff-of-striking"
        | "vorpal-sword" => 3,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(item: &str, base_item: Option<&str>) -> InventoryEntry {
        InventoryEntry {
            item: item.to_string(),
            quantity: 1,
            equipped: true,
            attuned: false,
            base_item: base_item.map(str::to_string),
        }
    }

    fn resolved(item: &str, base_item: Option<&str>) -> Result<String, WeaponError> {
        let items = ItemCatalog::load().unwrap();
        resolve_weapon(&entry(item, base_item), &items).map(|i| i.base.index.clone())
    }

    #[test]
    fn plain_weapons_are_themselves() {
        assert_eq!(resolved("longsword", None), Ok("longsword".to_string()));
        assert_eq!(
            resolved("longsword", Some("dagger")),
            Ok("longsword".to_string())
        );
    }

    #[test]
    fn staffs_and_fixed_magic_weapons() {
        assert_eq!(
            resolved("staff-of-fire", None),
            Ok("quarterstaff".to_string())
        );
        assert_eq!(resolved("dagger-of-venom", None), Ok("dagger".to_string()));
        assert_eq!(resolved("oathbow", None), Ok("longbow".to_string()));
    }

    #[test]
    fn open_magic_weapons_need_a_valid_base() {
        assert_eq!(
            resolved("weapon-1", None),
            Err(WeaponError::NeedsBaseWeapon("weapon-1".to_string()))
        );
        assert_eq!(
            resolved("weapon-1", Some("longsword")),
            Ok("longsword".to_string())
        );
        assert_eq!(
            resolved("flame-tongue", Some("rapier")),
            Ok("rapier".to_string())
        );
        assert_eq!(
            resolved("flame-tongue", Some("dagger")),
            Err(WeaponError::InvalidBaseWeapon {
                item: "flame-tongue".to_string(),
                base: "dagger".to_string()
            })
        );
        assert!(resolved("vorpal-sword", Some("rapier")).is_err());
        assert_eq!(resolved("weapon-1", Some("shield")).ok(), None);
    }

    #[test]
    fn other_items_are_not_weapons() {
        assert_eq!(
            resolved("cloak-of-protection", None),
            Err(WeaponError::NotAWeapon("cloak-of-protection".to_string()))
        );
        assert_eq!(
            resolved("arrow-of-slaying", None),
            Err(WeaponError::NotAWeapon("arrow-of-slaying".to_string()))
        );
    }

    #[test]
    fn every_listed_base_exists() {
        let items = ItemCatalog::load().unwrap();
        for list in [SWORDS, SLASHING_SWORDS, AXES, AXES_AND_SWORDS] {
            for index in list {
                assert!(items.get(index).and_then(Item::weapon).is_some(), "{index}");
            }
        }
        for item in items.all() {
            if let Some(BaseWeapon::Fixed(index)) = base_weapon(item) {
                assert!(items.get(index).and_then(Item::weapon).is_some(), "{index}");
            }
        }
        let weapon_1 = items.get("weapon-1").unwrap();
        assert_eq!(base_weapon_choices(weapon_1, &items).len(), 37);
    }

    #[test]
    fn magic_bonuses() {
        assert_eq!(magic_weapon_bonus("weapon-2"), 2);
        assert_eq!(magic_weapon_bonus("staff-of-power"), 2);
        assert_eq!(magic_weapon_bonus("staff-of-fire"), 0);
        assert_eq!(magic_weapon_bonus("longsword"), 0);
    }
}
