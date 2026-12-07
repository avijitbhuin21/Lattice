Add transfers between accounts.

Add a public module `transfers` (`src/transfers.rs`, declared in `lib.rs`) with
`pub fn transfer(bank: &mut Bank, src: &str, dst: &str, cents: i64) -> Result<(), BankError>`.
It moves money using the bank's existing public methods for taking money out of and putting
money into an account, so both histories record it. Transferring to the same account returns
`Err(BankError::InvalidAmount)`; an unknown `dst` returns `NoSuchAccount` without changing
anything; if `src` lacks funds the bank's error propagates and no balance changes. Add a CLI
command `transfer <src> <dst> <amount>` returning `"ok"`.
