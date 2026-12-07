Support overdraft limits.

`Ledger.open(name, overdraft=0)` takes an optional overdraft limit in cents (negative raises
`ValueError`). Withdrawing is allowed as long as the resulting balance is not below
`-overdraft`; otherwise it raises `ValueError("insufficient funds")` as before. Balances can
therefore be negative, and the CLI's `balance` command shows them with a leading minus sign
(for example `-$1.50`, which the existing formatter already produces).
