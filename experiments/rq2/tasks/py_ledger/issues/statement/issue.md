Add an account statement.

Create `report.py` with `statement(ledger, name) -> str`. It returns one line per history entry,
oldest first, formatted as `"<kind> <amount>"`, followed by a final line `"balance <amount>"`.
Amounts use the repository's existing cents formatter (for example `$5.00`). Example for an
account that received 5.00 and then paid out 2.00:

```
deposit $5.00
withdraw $2.00
balance $3.00
```

An unknown account raises `KeyError`.
