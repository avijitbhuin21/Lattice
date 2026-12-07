Add percentage discounts to orders.

`Order.apply_discount(percent: int)` stores a discount of `percent` percent (0-100 inclusive;
anything else raises `ValueError`). `Order.total()` must return the subtotal minus the discount,
where the discount amount is `subtotal * percent // 100` (rounded down). Calling
`apply_discount` again replaces the previous discount. `place()` returns the discounted total.
