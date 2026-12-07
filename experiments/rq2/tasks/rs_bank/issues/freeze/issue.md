Allow freezing accounts.

Add a `BankError::Frozen(String)` variant (displayed as `account <name> is frozen`) and
`Bank::freeze(&mut self, name: &str) -> Result<(), BankError>` (unknown account →
`NoSuchAccount`). Any later attempt to put money into or take money out of a frozen account
returns `Err(BankError::Frozen(name))` and changes nothing; `balance` and `history` still work.
Add a CLI command `freeze <name>` returning `"ok"`.
