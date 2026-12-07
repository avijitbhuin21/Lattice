Add interest payments.

Add a public module `interest` (`src/interest.rs`, declared in `lib.rs`) with
`pub fn apply_interest(bank: &mut Bank, rate_bp: i64) -> Result<Vec<(String, i64)>, BankError>`.
For every account (in name order) with a positive balance it pays `balance * rate_bp / 10000`
cents (integer division; 1 bp = 0.01%) into the account, using the bank's existing public
method for adding money, and skips accounts where that amount is 0. It returns the
`(name, amount)` pairs that were paid. A negative rate returns `Err(BankError::InvalidAmount)`.
