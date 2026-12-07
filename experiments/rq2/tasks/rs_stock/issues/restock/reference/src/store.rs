//! A store's stock levels.
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StockError {
    UnknownItem(String),
    Duplicate(String),
    OutOfStock(String),
    InvalidQty,
}

impl std::fmt::Display for StockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StockError::UnknownItem(s) => write!(f, "unknown item {s}"),
            StockError::Duplicate(s) => write!(f, "duplicate item {s}"),
            StockError::OutOfStock(s) => write!(f, "out of stock {s}"),
            StockError::InvalidQty => write!(f, "invalid quantity"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub price: u64,
    pub qty: u64,
}

#[derive(Default)]
pub struct Store {
    items: BTreeMap<String, Item>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_item(&mut self, sku: &str, price: u64, qty: u64) -> Result<(), StockError> {
        if self.items.contains_key(sku) {
            return Err(StockError::Duplicate(sku.into()));
        }
        self.items.insert(sku.into(), Item { price, qty });
        Ok(())
    }

    pub fn item(&self, sku: &str) -> Result<&Item, StockError> {
        self.items.get(sku).ok_or_else(|| StockError::UnknownItem(sku.into()))
    }

    pub fn sell(&mut self, sku: &str, qty: u64) -> Result<u64, StockError> {
        let item = self.items.get_mut(sku).ok_or_else(|| StockError::UnknownItem(sku.into()))?;
        if qty > item.qty {
            return Err(StockError::OutOfStock(sku.into()));
        }
        item.qty -= qty;
        Ok(item.price * qty)
    }

    pub fn restock(&mut self, sku: &str, qty: u64) -> Result<(), StockError> {
        if qty == 0 {
            return Err(StockError::InvalidQty);
        }
        let item = self.items.get_mut(sku).ok_or_else(|| StockError::UnknownItem(sku.into()))?;
        item.qty += qty;
        Ok(())
    }

    pub fn skus(&self) -> Vec<String> {
        self.items.keys().cloned().collect()
    }
}
