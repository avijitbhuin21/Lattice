Add an account statement.

Add a public module `report` (in `src/report.rs`, declared in `lib.rs`) with
`pub fn statement(bank: &Bank, name: &str) -> Result<String, BankError>`. It returns one line per
history entry, oldest first, as `"<kind> <amount>"`, then a final line `"balance <amount>"`,
joined with `\n` (no trailing newline). Amounts use the crate's existing cents formatter (for
example `$5.00`). An unknown account returns `Err(BankError::NoSuchAccount(name))`.
