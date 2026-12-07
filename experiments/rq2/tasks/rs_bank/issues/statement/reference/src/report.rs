//! Account reports.
use crate::bank::{Bank, BankError};
use crate::money::fmt;

pub fn statement(bank: &Bank, name: &str) -> Result<String, BankError> {
    let mut lines: Vec<String> =
        bank.history(name)?.iter().map(|(k, c)| format!("{k} {}", fmt(*c))).collect();
    lines.push(format!("balance {}", fmt(bank.balance(name)?)));
    Ok(lines.join("\n"))
}
