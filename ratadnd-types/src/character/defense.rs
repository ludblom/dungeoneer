use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub enum Defense {
    Resistance(String),
    SaveAdvantage(String),
    Immunity(String),
}
