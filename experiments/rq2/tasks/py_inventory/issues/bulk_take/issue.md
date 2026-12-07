Add an all-or-nothing bulk removal.

Add `Inventory.remove_many(quantities: dict[str, int])` that removes several SKUs' stock at
once, reusing the existing single-item removal method. It is atomic: if any SKU is unknown
(`KeyError`) or has insufficient stock (`ValueError`), nothing is removed. Also make
`Order.place()` use it so that a failing order leaves the inventory untouched.
