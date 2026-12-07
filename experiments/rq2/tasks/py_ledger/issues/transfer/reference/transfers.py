"""Moving money between accounts."""


def transfer(ledger, src: str, dst: str, cents: int) -> None:
    if src == dst:
        raise ValueError("cannot transfer to the same account")
    ledger.balance(dst)
    ledger.withdraw(src, cents)
    ledger.deposit(dst, cents)
