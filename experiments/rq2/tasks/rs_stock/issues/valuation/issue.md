Add a stock valuation.

Add a public module `valuation` (`src/valuation.rs`, declared in `lib.rs`) with
`pub fn total_value(store: &Store) -> u64` (sum of price × qty over all items) and
`pub fn value_line(store: &Store) -> String` returning `"value <amount>"` with the amount formatted
by the crate's existing price formatter. Add a CLI command `value` returning `value_line`.
