"""Account reports."""
from money import fmt


def statement(ledger, name: str) -> str:
    lines = [f"{kind} {fmt(cents)}" for kind, cents in ledger.history(name)]
    lines.append(f"balance {fmt(ledger.balance(name))}")
    return "\n".join(lines)
