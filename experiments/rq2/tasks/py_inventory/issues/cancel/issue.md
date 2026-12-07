Allow cancelling a placed order.

Orders get a `status` attribute: `"open"` initially, `"placed"` after `place()`, and
`"cancelled"` after `cancel()`. `cancel()` is only valid on a placed order; it puts every line's
quantity back into the inventory. Calling `place()` on an order that is not open, or `cancel()`
on an order that is not placed, raises `ValueError`.
