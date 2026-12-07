Discount large sales.

Selling 10 or more units of an item in one `sell` call gives 10% off that sale's amount:
`amount - amount / 10` (integer division). Smaller sales are unchanged. Update existing tests that
depend on the old behaviour.
