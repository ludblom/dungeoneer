use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct HitPoints {
    pub damage_taken: u32,
    pub temporary: u32,
}
