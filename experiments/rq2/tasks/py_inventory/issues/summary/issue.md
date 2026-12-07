Add an order summary to the reports.

Add `report.order_summary(order) -> str`. One line per order line, in insertion order:
`"<sku> x<qty> = <line amount>"`, then a final line `"TOTAL <order.total()>"`. Amounts use
the existing `format_cents`. Example: `"A1 x2 = $2.40"` and `"TOTAL $2.40"`.
