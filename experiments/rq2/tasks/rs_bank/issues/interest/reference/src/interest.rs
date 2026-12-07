//! Interest payments.
use crate::bank::{Bank, BankError};

pub fn apply_interest(bank: &mut Bank, rate_bp: i64) -> Result<Vec<(String, i64)>, BankError> {
    if rate_bp < 0 {
        return Err(BankError::InvalidAmount);
    }
    let mut paid = Vec::new();
    for name in bank.names() {
        let amount = bank.balance(&name)? * rate_bp / 10000;
        if amount > 0 {
            bank.deposit(&name, amount)?;
            paid.push((name, amount));
        }
    }
    Ok(paid)
}
