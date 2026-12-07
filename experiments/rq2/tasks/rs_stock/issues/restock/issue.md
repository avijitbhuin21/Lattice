Add restocking.

Add `Store::restock(&mut self, sku: &str, qty: u64) -> Result<(), StockError>`, which adds `qty`
units (unknown SKU returns `UnknownItem`; `qty == 0` returns a new `StockError::InvalidQty`
variant, displayed as `invalid quantity`). Add a CLI command `restock <sku> <qty>` returning `"ok"`.
