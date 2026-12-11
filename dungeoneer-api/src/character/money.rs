use std::fmt;

use dungeoneer_types::character::money::{CoinUnit, Wallet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoneyError {
    NotEnough { have: i64, need: i64 },
    TooMany,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoneyError::NotEnough { have, need } => {
                write!(f, "not enough coins: you have {have}, need {need}")
            }
            MoneyError::TooMany => write!(f, "that is too many coins"),
        }
    }
}

impl std::error::Error for MoneyError {}

pub fn coins_mut(wallet: &mut Wallet, unit: CoinUnit) -> &mut i64 {
    match unit {
        CoinUnit::Pp => &mut wallet.pp,
        CoinUnit::Gp => &mut wallet.gp,
        CoinUnit::Ep => &mut wallet.ep,
        CoinUnit::Sp => &mut wallet.sp,
        CoinUnit::Cp => &mut wallet.cp,
    }
}

pub fn change_coins(wallet: &mut Wallet, unit: CoinUnit, amount: i64) -> Result<i64, MoneyError> {
    let coins = coins_mut(wallet, unit);
    let new_total = coins.checked_add(amount).ok_or(MoneyError::TooMany)?;
    if new_total < 0 {
        return Err(MoneyError::NotEnough {
            have: *coins,
            need: -amount,
        });
    }
    *coins = new_total;
    Ok(new_total)
}
