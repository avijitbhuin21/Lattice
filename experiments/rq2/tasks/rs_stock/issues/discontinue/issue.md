Allow discontinuing items.

Add `Store::discontinue(&mut self, sku: &str) -> Result<Item, StockError>` that removes the item
and returns it (unknown SKU returns `UnknownItem`). Add a CLI command `drop <sku>` returning
`"dropped <qty>"` with the removed item's quantity.
