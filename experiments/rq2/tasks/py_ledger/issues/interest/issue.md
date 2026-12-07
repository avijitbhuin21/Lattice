Add monthly interest.

Create `interest.py` with `apply_interest(ledger, rate_bp: int) -> dict[str, int]`. For every
account with a positive balance it pays `balance * rate_bp // 10000` cents (1 bp = 0.01%) into
the account using the ledger's existing public method for adding money, skipping accounts where
that amount is 0. It returns `{name: interest_paid}` for the accounts that were paid. A negative
rate raises `ValueError`.
