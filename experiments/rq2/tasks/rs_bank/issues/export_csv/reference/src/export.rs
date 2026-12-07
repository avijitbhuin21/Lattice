//! Exports.
use crate::bank::Bank;
use crate::money::fmt;

pub fn balances_csv(bank: &Bank) -> String {
    let mut lines = vec!["name,balance".to_string()];
    for name in bank.names() {
        lines.push(format!("{name},{}", fmt(bank.balance(&name).unwrap_or(0))));
    }
    lines.join("\n")
}
