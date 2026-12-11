use std::fmt;

use dungeoneer_types::character::money::{CoinUnit, Wallet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoneyError {
    NotEnough { have: u64, need: u64 },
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

pub fn coins_mut(wallet: &mut Wallet, unit: CoinUnit) -> &mut u64 {
    match unit {
        CoinUnit::Pp => &mut wallet.pp,
        CoinUnit::Gp => &mut wallet.gp,
        CoinUnit::Ep => &mut wallet.ep,
        CoinUnit::Sp => &mut wallet.sp,
        CoinUnit::Cp => &mut wallet.cp,
    }
}

pub fn change_coins(wallet: &mut Wallet, unit: CoinUnit, amount: i64) -> Result<u64, MoneyError> {
    let coins = coins_mut(wallet, unit);
    let new_total = match coins.checked_add_signed(amount) {
        Some(total) => total,
        None if amount < 0 => {
            return Err(MoneyError::NotEnough {
                have: *coins,
                need: amount.unsigned_abs(),
            })
        }
        None => return Err(MoneyError::TooMany),
    };
    *coins = new_total;
    Ok(new_total)
}
