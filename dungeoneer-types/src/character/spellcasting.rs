use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ExpendedSlots {
    #[serde(default)]
    pub spell_slots: [u32; 9],
    #[serde(default)]
    pub pact_slots: u32,
}
