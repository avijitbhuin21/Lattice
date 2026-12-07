Add transfers between accounts.

Create `transfers.py` with `transfer(ledger, src: str, dst: str, cents: int) -> None`. It moves
`cents` from `src` to `dst` using the ledger's existing public methods for taking money out of
and putting money into an account, so both histories record the movement. A transfer to the
same account raises `ValueError`. If `src` lacks funds the ledger's own `ValueError` propagates
and neither balance changes. Also add a CLI command `transfer <src> <dst> <amount>` that returns
`"ok"` (errors use the CLI's existing `"error: ..."` handling).
