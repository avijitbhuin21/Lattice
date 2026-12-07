//! Reports.
use crate::price::price_str;
use crate::store::Store;

pub fn stock_report(store: &Store) -> String {
    store
        .skus()
        .iter()
        .filter_map(|s| store.item(s).ok().map(|i| format!("{s} x{} @ {}", i.qty, price_str(i.price))))
        .collect::<Vec<_>>()
        .join("\n")
}
