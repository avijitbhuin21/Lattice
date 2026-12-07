"""A line-oriented command interface to a ledger."""
from accounts import Ledger
from export import balances_csv
from money import fmt, parse_amount


def run(ledger: Ledger, line: str) -> str:
    parts = line.split()
    if not parts:
        return "error: empty command"
    cmd, args = parts[0], parts[1:]
    try:
        if cmd == "open" and len(args) == 1:
            ledger.open(args[0])
            return "ok"
        if cmd == "deposit" and len(args) == 2:
            ledger.deposit(args[0], parse_amount(args[1]))
            return "ok"
        if cmd == "withdraw" and len(args) == 2:
            ledger.withdraw(args[0], parse_amount(args[1]))
            return "ok"
        if cmd == "balance" and len(args) == 1:
            return fmt(ledger.balance(args[0]))
        if cmd == "export" and not args:
            return balances_csv(ledger)
    except (KeyError, ValueError) as e:
        return f"error: {e}"
    return f"error: unknown command {line!r}"
