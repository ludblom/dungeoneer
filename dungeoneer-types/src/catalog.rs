mod equipment;

pub use equipment::EquipmentCatalog;

pub struct Catalog {
    pub equipment: EquipmentCatalog,
}

impl Catalog {
    pub fn load() -> Result<Catalog, serde_json::Error> {
        Ok(Catalog {
            equipment: EquipmentCatalog::load()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_everything() {
        let catalog = Catalog::load().expect("all SRD data should parse");
        assert!(catalog.equipment.armor("ring-mail").is_some());
    }
}
