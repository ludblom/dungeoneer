use std::collections::HashMap;

use dungeoneer_types::character::background::Background;

const BACKGROUNDS_JSON: &str = include_str!("../../data/5e-SRD-Backgrounds.json");

pub struct BackgroundCatalog {
    backgrounds: HashMap<String, Background>,
}

impl BackgroundCatalog {
    pub fn load() -> Result<BackgroundCatalog, serde_json::Error> {
        BackgroundCatalog::from_json(BACKGROUNDS_JSON)
    }

    pub fn from_json(backgrounds_json: &str) -> Result<BackgroundCatalog, serde_json::Error> {
        let backgrounds: Vec<Background> = serde_json::from_str(backgrounds_json)?;
        Ok(BackgroundCatalog {
            backgrounds: backgrounds
                .into_iter()
                .map(|b| (b.index.clone(), b))
                .collect(),
        })
    }

    pub fn get(&self, index: &str) -> Option<&Background> {
        self.backgrounds.get(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_the_srd_backgrounds() {
        let backgrounds = BackgroundCatalog::load().unwrap();
        let acolyte = backgrounds.get("acolyte").unwrap();
        assert_eq!(acolyte.name, "Acolyte");
        assert_eq!(acolyte.feature.name, "Shelter of the Faithful");
    }
}
