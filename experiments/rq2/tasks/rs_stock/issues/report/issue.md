Add a stock report.

Add a public module `report` (`src/report.rs`, declared in `lib.rs`) with
`pub fn stock_report(store: &Store) -> String`: one line per item in SKU order,
`"<sku> x<qty> @ <price>"`, prices formatted with the crate's existing price formatter, joined with
`\n` (no trailing newline; empty store gives `""`). Add a CLI command `report` returning the same.
