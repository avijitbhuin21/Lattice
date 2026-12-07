Allow closing accounts.

Add `Ledger.close(name)`. Only an account with a zero balance can be closed (otherwise
`ValueError("balance not zero")`). A closed account disappears from `names()`, and any later
`balance`, `deposit`, `withdraw` or `history` call on it raises `KeyError`. Also add a CLI
command `close <name>` returning `"ok"`.
