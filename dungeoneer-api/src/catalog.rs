mod items;
mod races;

pub use items::ItemCatalog;
pub use races::RaceCatalog;

pub struct Catalog {
    pub items: ItemCatalog,
    pub races: RaceCatalog,
}

impl Catalog {
    pub fn load() -> Result<Catalog, serde_json::Error> {
        Ok(Catalog {
            items: ItemCatalog::load()?,
            races: RaceCatalog::load()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_everything() {
        let catalog = Catalog::load().expect("all SRD data should parse");
        assert!(catalog.items.get("ring-mail").is_some());
        assert!(catalog.races.race("dwarf").is_some());
    }
}
