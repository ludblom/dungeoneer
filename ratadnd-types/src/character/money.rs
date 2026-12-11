use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CoinUnit {
    Cp,
    Sp,
    Ep,
    Gp,
    Pp,
}

#[derive(Default, Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Wallet {
    pub pp: u64,
    pub gp: u64,
    pub ep: u64,
    pub sp: u64,
    pub cp: u64,
}
