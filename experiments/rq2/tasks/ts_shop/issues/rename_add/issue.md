Rename `Cart.addItem` to `Cart.add`.

Rename the method `addItem(sku, unitCents, qty)` on `Cart` to `add(sku, unitCents, qty)` with
identical behaviour and error messages, update every caller in the repository (including tests),
and remove the old name entirely: `Cart` instances must no longer have an `addItem` method. The
CLI command stays `add`.
