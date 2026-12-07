//! A line-oriented command interface to a store.
use crate::price::{parse_price, price_str};
use crate::store::Store;

pub fn run(store: &mut Store, line: &str) -> String {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let result: Result<String, String> = match parts.as_slice() {
        ["add", sku, price, qty] => match (parse_price(price), qty.parse::<u64>()) {
            (Ok(p), Ok(q)) => store.add_item(sku, p, q).map(|_| "ok".into()).map_err(|e| e.to_string()),
            (Err(e), _) => Err(e),
            (_, Err(_)) => Err(format!("bad qty {qty}")),
        },
        ["sell", sku, qty] => match qty.parse::<u64>() {
            Ok(q) => store.sell(sku, q).map(price_str).map_err(|e| e.to_string()),
            Err(_) => Err(format!("bad qty {qty}")),
        },
        ["show", sku] => store
            .item(sku)
            .map(|i| format!("{sku} x{} @ {}", i.qty, price_str(i.price)))
            .map_err(|e| e.to_string()),
        ["restock", sku, qty] => match qty.parse::<u64>() {
            Ok(q) => store.restock(sku, q).map(|_| "ok".into()).map_err(|e| e.to_string()),
            Err(_) => Err(format!("bad qty {qty}")),
        },
        _ => Err(format!("unknown command {line}")),
    };
    match result {
        Ok(s) => s,
        Err(e) => format!("error: {e}"),
    }
}
