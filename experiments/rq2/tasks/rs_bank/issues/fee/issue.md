Add ATM withdrawals with a fee.

Add `pub const ATM_FEE: i64 = 25;` and
`Bank::atm_withdraw(&mut self, name: &str, cents: i64) -> Result<(), BankError>` in `src/bank.rs`.

- It takes out `cents` using the bank's existing public method for taking money out of an
  account, so the history records `("withdraw", cents)`.
- It then charges the fee, recorded as its own history entry `("fee", 25)` right after that.
- It only proceeds if the balance covers `cents + ATM_FEE`. Otherwise it returns
  `Err(BankError::InsufficientFunds)` and nothing changes.

Ordinary withdrawals are unchanged. Add a CLI command `atm <name> <amount>` that returns `"ok"`.
