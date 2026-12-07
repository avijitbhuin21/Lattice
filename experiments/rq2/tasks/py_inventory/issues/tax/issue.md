Add sales tax to orders.

`Order(inv, tax_bp=0)` takes an optional tax rate in basis points (1 bp = 0.01%, so 825 means
8.25%). Negative rates raise `ValueError`. `Order.total()` must add tax to the order amount:
`tax = amount * tax_bp // 10000` (rounded down), where `amount` is what `total()` returned
before this change. `subtotal()` is unchanged. Existing callers that pass only `inv` keep
working with no tax.
