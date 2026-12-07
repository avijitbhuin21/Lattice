Add per-item reorder levels and a low-stock query.

`Item` gets a `reorder_level: int = 0` field and `Inventory.add` accepts an optional
`reorder_level` keyword argument (default 0; negative raises `ValueError`).
`Inventory.low_stock()` returns the sorted list of SKUs whose `qty` is less than or equal to
their `reorder_level`.
