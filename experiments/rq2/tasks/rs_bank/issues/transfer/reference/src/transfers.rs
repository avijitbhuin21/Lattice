//! Moving money between accounts.
use crate::bank::{Bank, BankError};

pub fn transfer(bank: &mut Bank, src: &str, dst: &str, cents: i64) -> Result<(), BankError> {
    if src == dst {
        return Err(BankError::InvalidAmount);
    }
    bank.balance(dst)?;
    bank.withdraw(src, cents)?;
    bank.deposit(dst, cents)
}
