"""Interest payments."""


def apply_interest(ledger, rate_bp: int) -> dict[str, int]:
    if rate_bp < 0:
        raise ValueError("rate must be non-negative")
    paid: dict[str, int] = {}
    for name in ledger.names():
        amount = ledger.balance(name) * rate_bp // 10000
        if amount > 0:
            ledger.deposit(name, amount)
            paid[name] = amount
    return paid
