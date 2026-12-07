Rename `Inventory.remove_stock` to `Inventory.take`.

The name `remove_stock` is confusing next to `restock`. Rename the method to `take(sku, qty)`
with identical behaviour, update every caller in the repository, and remove the old name
entirely (no alias): `Inventory` must no longer have a `remove_stock` attribute.
