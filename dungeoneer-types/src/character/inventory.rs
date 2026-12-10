use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct InventoryEntry {
    pub item: String,
    pub quantity: u32,
    #[serde(default)]
    pub equipped: bool,
    #[serde(default)]
    pub attuned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_item: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Inventory {
    pub entries: Vec<InventoryEntry>,
}

impl Inventory {
    pub fn get(&self, item: &str) -> Option<&InventoryEntry> {
        self.entries.iter().find(|e| e.item == item)
    }

    pub fn get_mut(&mut self, item: &str) -> Option<&mut InventoryEntry> {
        self.entries.iter_mut().find(|e| e.item == item)
    }
}
