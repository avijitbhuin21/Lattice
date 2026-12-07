//! Accounts and their transaction history.
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BankError {
    NoSuchAccount(String),
    AccountExists(String),
    InvalidAmount,
    InsufficientFunds,
    Frozen(String),
}

impl std::fmt::Display for BankError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BankError::NoSuchAccount(n) => write!(f, "no such account {n}"),
            BankError::AccountExists(n) => write!(f, "account {n} exists"),
            BankError::InvalidAmount => write!(f, "amount must be positive"),
            BankError::InsufficientFunds => write!(f, "insufficient funds"),
            BankError::Frozen(n) => write!(f, "account {n} is frozen"),
        }
    }
}

#[derive(Default)]
pub struct Bank {
    balances: BTreeMap<String, i64>,
    history: BTreeMap<String, Vec<(String, i64)>>,
    frozen: std::collections::BTreeSet<String>,
}

impl Bank {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, name: &str) -> Result<(), BankError> {
        if self.balances.contains_key(name) {
            return Err(BankError::AccountExists(name.into()));
        }
        self.balances.insert(name.into(), 0);
        self.history.insert(name.into(), Vec::new());
        Ok(())
    }

    pub fn deposit(&mut self, name: &str, cents: i64) -> Result<(), BankError> {
        if self.frozen.contains(name) {
            return Err(BankError::Frozen(name.into()));
        }
        if cents <= 0 {
            return Err(BankError::InvalidAmount);
        }
        let bal = self.balances.get_mut(name).ok_or(BankError::NoSuchAccount(name.into()))?;
        *bal += cents;
        self.history.get_mut(name).unwrap().push(("deposit".into(), cents));
        Ok(())
    }

    pub fn withdraw(&mut self, name: &str, cents: i64) -> Result<(), BankError> {
        if self.frozen.contains(name) {
            return Err(BankError::Frozen(name.into()));
        }
        if cents <= 0 {
            return Err(BankError::InvalidAmount);
        }
        let bal = self.balances.get_mut(name).ok_or(BankError::NoSuchAccount(name.into()))?;
        if cents > *bal {
            return Err(BankError::InsufficientFunds);
        }
        *bal -= cents;
        self.history.get_mut(name).unwrap().push(("withdraw".into(), cents));
        Ok(())
    }

    pub fn freeze(&mut self, name: &str) -> Result<(), BankError> {
        self.balance(name)?;
        self.frozen.insert(name.into());
        Ok(())
    }

    pub fn balance(&self, name: &str) -> Result<i64, BankError> {
        self.balances.get(name).copied().ok_or(BankError::NoSuchAccount(name.into()))
    }

    pub fn history(&self, name: &str) -> Result<Vec<(String, i64)>, BankError> {
        self.history.get(name).cloned().ok_or(BankError::NoSuchAccount(name.into()))
    }

    pub fn names(&self) -> Vec<String> {
        self.balances.keys().cloned().collect()
    }
}
