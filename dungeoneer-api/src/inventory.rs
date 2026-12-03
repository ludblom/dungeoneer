use dungeoneer_types::item::{Item, ItemKind};

pub fn is_equippable(item: &Item) -> bool {
    match &item.kind {
        ItemKind::Armor(_) | ItemKind::Weapon(_) => true,
        ItemKind::Magic(m) => !matches!(
            m.equipment_category.index.as_str(),
            "potion" | "scroll" | "ammunition"
        ),
        ItemKind::Other => false,
    }
}
