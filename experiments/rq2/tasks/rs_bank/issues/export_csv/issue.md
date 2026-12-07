Add a CSV export of balances.

Add a public module `export` (`src/export.rs`, declared in `lib.rs`) with
`pub fn balances_csv(bank: &Bank) -> String`: a header `name,balance` and one line per account
in name order, the balance formatted with the crate's existing cents formatter (for example
`a,$3.00`), joined with `\n`, no trailing newline. Add a CLI command `export` returning the same
text.
