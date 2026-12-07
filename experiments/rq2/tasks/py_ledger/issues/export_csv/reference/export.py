"""Exports."""
from money import fmt


def balances_csv(ledger) -> str:
    lines = ["name,balance"]
    lines += [f"{n},{fmt(ledger.balance(n))}" for n in ledger.names()]
    return "\n".join(lines)
