use dungeoneer_types::character::inventory::Inventory;

use crate::catalog::ItemCatalog;
use crate::character::inventory::{equipped_armor, is_active};
use crate::equipment::armor::UnarmoredDefense;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ItemBonuses {
    pub armor_class: i64,
    pub saving_throws: i64,
}

pub fn item_bonuses(inventory: &Inventory, items: &ItemCatalog) -> ItemBonuses {
    let (body, shield) = equipped_armor(inventory, items);
    let mut bonuses = ItemBonuses::default();
    for entry in inventory.entries.iter().filter(|e| is_active(e, items)) {
        match entry.item.as_str() {
            "bracers-of-defense" if body.is_none() && shield.is_none() => {
                bonuses.armor_class += 2;
            }
            "cloak-of-protection" | "ring-of-protection" => {
                bonuses.armor_class += 1;
                bonuses.saving_throws += 1;
            }
            "ioun-stone-of-protection" => bonuses.armor_class += 1,
            _ => {}
        }
    }
    bonuses
}

pub fn item_unarmored_defenses(
    inventory: &Inventory,
    items: &ItemCatalog,
) -> Vec<UnarmoredDefense> {
    inventory
        .entries
        .iter()
        .filter(|e| is_active(e, items))
        .filter_map(|entry| match entry.item.as_str() {
            "robe-of-the-archmagi" => Some(UnarmoredDefense {
                base: 15,
                extra_ability: None,
                allows_shield: true,
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::inventory::{add_item, set_attuned, set_equipped};

    fn wear(inventory: &mut Inventory, items: &ItemCatalog, index: &str, attune: bool) {
        add_item(inventory, items, index, 1).unwrap();
        set_equipped(inventory, items, index, true).unwrap();
        if attune {
            set_attuned(inventory, items, index, true).unwrap();
        }
    }

    #[test]
    fn protection_items_need_attunement() {
        let items = ItemCatalog::load().unwrap();
        let mut inv = Inventory::default();
        wear(&mut inv, &items, "cloak-of-protection", false);
        assert_eq!(item_bonuses(&inv, &items), ItemBonuses::default());
        set_attuned(&mut inv, &items, "cloak-of-protection", true).unwrap();
        wear(&mut inv, &items, "ring-of-protection", true);
        assert_eq!(
            item_bonuses(&inv, &items),
            ItemBonuses {
                armor_class: 2,
                saving_throws: 2
            }
        );
    }

    #[test]
    fn bracers_only_without_armor_and_shield() {
        let items = ItemCatalog::load().unwrap();
        let mut inv = Inventory::default();
        wear(&mut inv, &items, "bracers-of-defense", true);
        assert_eq!(item_bonuses(&inv, &items).armor_class, 2);
        wear(&mut inv, &items, "shield", false);
        assert_eq!(item_bonuses(&inv, &items).armor_class, 0);
    }

    #[test]
    fn robe_gives_unarmored_defense() {
        let items = ItemCatalog::load().unwrap();
        let mut inv = Inventory::default();
        wear(&mut inv, &items, "robe-of-the-archmagi", false);
        assert!(item_unarmored_defenses(&inv, &items).is_empty());
        set_attuned(&mut inv, &items, "robe-of-the-archmagi", true).unwrap();
        assert_eq!(item_unarmored_defenses(&inv, &items)[0].base, 15);
    }
}
