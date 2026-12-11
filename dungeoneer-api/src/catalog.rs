mod backgrounds;
mod classes;
mod items;
mod races;
mod spells;

pub use backgrounds::BackgroundCatalog;
pub use classes::ClassCatalog;
pub use items::ItemCatalog;
pub use races::RaceCatalog;
pub use spells::SpellCatalog;

pub struct Catalog {
    pub backgrounds: BackgroundCatalog,
    pub classes: ClassCatalog,
    pub items: ItemCatalog,
    pub races: RaceCatalog,
    pub spells: SpellCatalog,
}

impl Catalog {
    pub fn load() -> Result<Catalog, serde_json::Error> {
        Ok(Catalog {
            backgrounds: BackgroundCatalog::load()?,
            classes: ClassCatalog::load()?,
            items: ItemCatalog::load()?,
            races: RaceCatalog::load()?,
            spells: SpellCatalog::load()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_everything() {
        let catalog = Catalog::load().expect("all SRD data should parse");
        assert!(catalog.classes.class("fighter").is_some());
        assert!(catalog.items.get("ring-mail").is_some());
        assert!(catalog.races.race("dwarf").is_some());
    }
}
