//! Stock valuation.
use crate::price::price_str;
use crate::store::Store;

pub fn total_value(store: &Store) -> u64 {
    store.skus().iter().filter_map(|s| store.item(s).ok()).map(|i| i.price * i.qty).sum()
}

pub fn value_line(store: &Store) -> String {
    format!("value {}", price_str(total_value(store)))
}
