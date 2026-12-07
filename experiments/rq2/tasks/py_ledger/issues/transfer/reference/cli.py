"""A line-oriented command interface to a ledger."""
from accounts import Ledger
from money import fmt, parse_amount
from transfers import transfer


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
        if cmd == "transfer" and len(args) == 3:
            transfer(ledger, args[0], args[1], parse_amount(args[2]))
            return "ok"
    except (KeyError, ValueError) as e:
        return f"error: {e}"
    return f"error: unknown command {line!r}"
