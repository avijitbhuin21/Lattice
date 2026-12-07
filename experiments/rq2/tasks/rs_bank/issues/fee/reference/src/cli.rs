//! A line-oriented command interface to a bank.
use crate::bank::Bank;
use crate::money::{fmt, parse_amount};

pub fn run(bank: &mut Bank, line: &str) -> String {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let result: Result<String, String> = match parts.as_slice() {
        ["open", name] => bank.open(name).map(|_| "ok".into()).map_err(|e| e.to_string()),
        ["deposit", name, amt] => parse_amount(amt)
            .and_then(|c| bank.deposit(name, c).map_err(|e| e.to_string()))
            .map(|_| "ok".into()),
        ["withdraw", name, amt] => parse_amount(amt)
            .and_then(|c| bank.withdraw(name, c).map_err(|e| e.to_string()))
            .map(|_| "ok".into()),
        ["atm", name, amt] => parse_amount(amt)
            .and_then(|c| bank.atm_withdraw(name, c).map_err(|e| e.to_string()))
            .map(|_| "ok".into()),
        ["balance", name] => bank.balance(name).map(fmt).map_err(|e| e.to_string()),
        _ => Err(format!("unknown command {line}")),
    };
    match result {
        Ok(s) => s,
        Err(e) => format!("error: {e}"),
    }
}
