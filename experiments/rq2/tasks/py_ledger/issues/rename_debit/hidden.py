import pytest

from accounts import Ledger
from cli import run


def test_credit_debit():
    l = Ledger()
    l.open("a")
    l.credit("a", 500)
    l.debit("a", 120)
    assert l.balance("a") == 380
    assert l.history("a") == [("deposit", 500), ("withdraw", 120)]
    with pytest.raises(ValueError):
        l.debit("a", 1000)
    assert not hasattr(l, "deposit") and not hasattr(l, "withdraw")


def test_cli_commands_unchanged():
    l = Ledger()
    run(l, "open a")
    assert run(l, "deposit a 2.00") == "ok"
    assert run(l, "withdraw a 0.50") == "ok"
    assert l.balance("a") == 150
