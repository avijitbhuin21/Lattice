Add a CSV export of all balances.

Create `export.py` with `balances_csv(ledger) -> str`: a header line `name,balance` followed by
one line per account in name order, where the balance is formatted with the repository's
existing cents formatter (for example `a,$3.00`). Lines are joined with `\n` and there is no
trailing newline. Also add a CLI command `export` that returns the same text.
