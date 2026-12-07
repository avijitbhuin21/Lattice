//! Bulk loading.
use crate::price::parse_price;
use crate::store::Store;

pub fn seed(store: &mut Store, text: &str) -> Result<usize, String> {
    let mut rows: Vec<(String, u64, u64)> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != 3 {
            return Err(format!("bad line {line}"));
        }
        let qty: u64 = f[2].parse().map_err(|_| format!("bad qty {}", f[2]))?;
        if store.item(f[0]).is_ok() || rows.iter().any(|r| r.0 == f[0]) {
            return Err(format!("duplicate item {}", f[0]));
        }
        rows.push((f[0].to_string(), parse_price(f[1])?, qty));
    }
    for (sku, price, qty) in &rows {
        store.add_item(sku, *price, *qty).map_err(|e| e.to_string())?;
    }
    Ok(rows.len())
}
