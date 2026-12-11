use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct HitPoints {
    pub damage_taken: u32,
    pub temporary: u32,
    #[serde(default)]
    pub death_saves: DeathSaves,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeathSaves {
    pub successes: u8,
    pub failures: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathState {
    Dying(DeathSaves),
    Stable,
    Dead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathSaveOutcome {
    Success,
    Failure,
    TwoFailures,
    BackOnYourFeet,
}
