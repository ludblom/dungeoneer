use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;

use dungeoneer_types::character::{Character, SaveFile};

pub const CURRENT_VERSION: u32 = 0;

#[derive(Debug)]
pub enum SaveError {
    Io(io::Error),
    Json(serde_json::Error),
    UnsupportedVersion(u32),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Io(e) => write!(f, "could not read or write the save file: {e}"),
            SaveError::Json(e) => write!(f, "the save file is not valid: {e}"),
            SaveError::UnsupportedVersion(v) => write!(
                f,
                "save file version {v} is newer than supported version {CURRENT_VERSION}"
            ),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<io::Error> for SaveError {
    fn from(e: io::Error) -> SaveError {
        SaveError::Io(e)
    }
}

impl From<serde_json::Error> for SaveError {
    fn from(e: serde_json::Error) -> SaveError {
        SaveError::Json(e)
    }
}

pub fn to_json(character: &Character) -> Result<String, SaveError> {
    let save = SaveFile {
        version: CURRENT_VERSION,
        character: character.clone(),
    };
    Ok(serde_json::to_string_pretty(&save)?)
}

pub fn from_json(json: &str) -> Result<Character, SaveError> {
    let save: SaveFile = serde_json::from_str(json)?;
    if save.version > CURRENT_VERSION {
        return Err(SaveError::UnsupportedVersion(save.version));
    }
    Ok(save.character)
}

pub fn save(path: &Path, character: &Character) -> Result<(), SaveError> {
    let json = to_json(character)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, json)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Character, SaveError> {
    let json = fs::read_to_string(path)?;
    from_json(&json)
}

pub fn characters_dir() -> Option<PathBuf> {
    dirs::document_dir().map(|d| d.join("Dungeoneer").join("Characters"))
}

pub type CharacterFile = (PathBuf, Result<Character, SaveError>);

pub fn list_characters(dir: &Path) -> Result<Vec<CharacterFile>, SaveError> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            paths.push(path);
        }
    }
    paths.sort();

    Ok(paths
        .into_iter()
        .map(|path| {
            let character = load(&path);
            (path, character)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dungeoneer_types::character::inventory::InventoryEntry;
    use dungeoneer_types::character::race::RaceSelection;

    fn hill_dwarf() -> Character {
        let mut character = Character {
            name: "Thorin".to_string(),
            race: RaceSelection {
                race: "dwarf".to_string(),
                subrace: Some("hill-dwarf".to_string()),
                ..Default::default()
            },
            ..Default::default()
        };
        character.base_scores.con = 14;
        character.wallet.gp = 10;
        character.inventory.entries.push(InventoryEntry {
            item: "chain-mail".to_string(),
            quantity: 1,
            equipped: true,
            attuned: false,
            base_item: None,
        });
        character
    }

    #[test]
    fn round_trip_keeps_everything() {
        let character = hill_dwarf();
        let json = to_json(&character).unwrap();
        assert_eq!(from_json(&json).unwrap(), character);
    }

    #[test]
    fn json_contains_version() {
        let json = to_json(&hill_dwarf()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["version"], CURRENT_VERSION);
    }

    #[test]
    fn rejects_newer_version() {
        let json = to_json(&hill_dwarf())
            .unwrap()
            .replace("\"version\": 0", "\"version\": 99");
        assert!(matches!(
            from_json(&json),
            Err(SaveError::UnsupportedVersion(99))
        ));
    }

    #[test]
    fn rejects_broken_json() {
        assert!(matches!(from_json("{ not json"), Err(SaveError::Json(_))));
    }

    #[test]
    fn save_and_load_file() {
        let path = std::env::temp_dir().join("dungeoneer-save-test.json");
        let character = hill_dwarf();
        save(&path, &character).unwrap();
        assert_eq!(load(&path).unwrap(), character);
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn list_characters_sorted_and_keeps_broken_files() {
        let dir = std::env::temp_dir().join("dungeoneer-list-test");
        fs::create_dir_all(&dir).unwrap();
        let mut gimli = hill_dwarf();
        gimli.name = "Gimli".to_string();
        save(&dir.join("thorin.json"), &hill_dwarf()).unwrap();
        save(&dir.join("gimli.json"), &gimli).unwrap();
        fs::write(dir.join("broken.json"), "{ not json").unwrap();
        fs::write(dir.join("notes.txt"), "not a save").unwrap();

        let list = list_characters(&dir).unwrap();
        let names: Vec<_> = list
            .iter()
            .map(|(path, _)| path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(names, ["broken.json", "gimli.json", "thorin.json"]);
        assert!(matches!(list[0].1, Err(SaveError::Json(_))));
        assert_eq!(list[1].1.as_ref().unwrap().name, "Gimli");
        assert_eq!(list[2].1.as_ref().unwrap().name, "Thorin");

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn list_characters_missing_folder_is_an_error() {
        let dir = std::env::temp_dir().join("dungeoneer-does-not-exist");
        assert!(matches!(list_characters(&dir), Err(SaveError::Io(_))));
    }
}
