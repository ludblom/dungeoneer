use std::fmt;

use dungeoneer_types::character::background::{Background, BackgroundFeature, BackgroundSelection};
use dungeoneer_types::character::skill::Skill;

use crate::catalog::BackgroundCatalog;
use crate::character::class::skill_from_index;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackgroundError {
    UnknownBackground(String),
}

impl fmt::Display for BackgroundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackgroundError::UnknownBackground(index) => {
                write!(f, "unknown background \"{index}\"")
            }
        }
    }
}

impl std::error::Error for BackgroundError {}

fn srd_background<'a>(
    index: &str,
    backgrounds: &'a BackgroundCatalog,
) -> Result<&'a Background, BackgroundError> {
    backgrounds
        .get(index)
        .ok_or_else(|| BackgroundError::UnknownBackground(index.to_string()))
}

pub fn background_name(selection: &BackgroundSelection, backgrounds: &BackgroundCatalog) -> String {
    match selection {
        BackgroundSelection::Srd(index) => backgrounds
            .get(index)
            .map(|b| b.name.clone())
            .unwrap_or_else(|| index.clone()),
        BackgroundSelection::Custom(custom) => custom.name.clone(),
    }
}

pub fn background_skills(
    selection: &BackgroundSelection,
    backgrounds: &BackgroundCatalog,
) -> Result<Vec<Skill>, BackgroundError> {
    match selection {
        BackgroundSelection::Srd(index) => Ok(srd_background(index, backgrounds)?
            .starting_proficiencies
            .iter()
            .filter_map(|p| skill_from_index(&p.index))
            .collect()),
        BackgroundSelection::Custom(custom) => Ok(custom.skills.clone()),
    }
}

pub fn background_feature<'a>(
    selection: &'a BackgroundSelection,
    backgrounds: &'a BackgroundCatalog,
) -> Result<Option<&'a BackgroundFeature>, BackgroundError> {
    match selection {
        BackgroundSelection::Srd(index) => Ok(Some(&srd_background(index, backgrounds)?.feature)),
        BackgroundSelection::Custom(custom) => Ok(custom.feature.as_ref()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeoneer_types::character::background::CustomBackground;

    #[test]
    fn srd_backgrounds_come_from_the_catalog() {
        let backgrounds = BackgroundCatalog::load().unwrap();
        let acolyte = BackgroundSelection::Srd("acolyte".to_string());
        assert_eq!(background_name(&acolyte, &backgrounds), "Acolyte");
        assert_eq!(
            background_skills(&acolyte, &backgrounds),
            Ok(vec![Skill::Insight, Skill::Religion])
        );
        assert_eq!(
            background_feature(&acolyte, &backgrounds)
                .unwrap()
                .map(|f| f.name.as_str()),
            Some("Shelter of the Faithful")
        );
    }

    #[test]
    fn unknown_srd_background_is_an_error() {
        let backgrounds = BackgroundCatalog::load().unwrap();
        let sage = BackgroundSelection::Srd("sage".to_string());
        assert_eq!(background_name(&sage, &backgrounds), "sage");
        assert_eq!(
            background_skills(&sage, &backgrounds),
            Err(BackgroundError::UnknownBackground("sage".to_string()))
        );
    }

    #[test]
    fn custom_backgrounds_use_what_was_typed() {
        let backgrounds = BackgroundCatalog::load().unwrap();
        let sage = BackgroundSelection::Custom(CustomBackground {
            name: "Sage".to_string(),
            skills: vec![Skill::History],
            feature: Some(BackgroundFeature {
                name: "Researcher".to_string(),
                desc: Vec::new(),
            }),
        });
        assert_eq!(background_name(&sage, &backgrounds), "Sage");
        assert_eq!(
            background_skills(&sage, &backgrounds),
            Ok(vec![Skill::History])
        );
        assert_eq!(
            background_feature(&sage, &backgrounds)
                .unwrap()
                .map(|f| f.name.as_str()),
            Some("Researcher")
        );
    }

    #[test]
    fn save_files_name_srd_backgrounds_or_spell_them_out() {
        let srd: BackgroundSelection = serde_json::from_str("\"acolyte\"").unwrap();
        assert_eq!(srd, BackgroundSelection::Srd("acolyte".to_string()));
        let custom: BackgroundSelection =
            serde_json::from_str(r#"{ "name": "Sage", "skills": ["history"] }"#).unwrap();
        assert_eq!(
            custom,
            BackgroundSelection::Custom(CustomBackground {
                name: "Sage".to_string(),
                skills: vec![Skill::History],
                feature: None,
            })
        );
    }
}
