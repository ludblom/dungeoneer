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
    pub pp: i64,
    pub gp: i64,
    pub ep: i64,
    pub sp: i64,
    pub cp: i64,
}

impl Wallet {
    pub fn pp_only(pp: i64) -> Wallet {
        Wallet {
            pp,
            gp: 0,
            ep: 0,
            sp: 0,
            cp: 0,
        }
    }

    pub fn gp_only(gp: i64) -> Wallet {
        Wallet {
            pp: 0,
            gp,
            ep: 0,
            sp: 0,
            cp: 0,
        }
    }

    pub fn ep_only(ep: i64) -> Wallet {
        Wallet {
            pp: 0,
            gp: 0,
            ep,
            sp: 0,
            cp: 0,
        }
    }

    pub fn sp_only(sp: i64) -> Wallet {
        Wallet {
            pp: 0,
            gp: 0,
            ep: 0,
            sp,
            cp: 0,
        }
    }

    pub fn cp_only(cp: i64) -> Wallet {
        Wallet {
            pp: 0,
            gp: 0,
            ep: 0,
            sp: 0,
            cp,
        }
    }
}
