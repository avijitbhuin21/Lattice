Validate prices and allow changing them.

`Inventory.add` must reject a `price_cents` that is not a positive integer with `ValueError`.
Add `Inventory.set_price(sku, price_cents)` with the same validation; it updates the item's
price, and orders compute their subtotal from the current price.
