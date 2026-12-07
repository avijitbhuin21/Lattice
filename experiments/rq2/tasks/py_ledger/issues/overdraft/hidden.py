import pytest

from accounts import Ledger
from cli import run


def test_overdraft():
    l = Ledger()
    l.open("a", overdraft=500)
    run(l, "deposit a 1.00")
    assert run(l, "withdraw a 2.50") == "ok"
    assert l.balance("a") == -150
    assert run(l, "balance a") == "-$1.50"
    assert run(l, "withdraw a 3.51").startswith("error:")
    assert l.balance("a") == -150
    with pytest.raises(ValueError):
        l.open("b", overdraft=-1)


def test_default_no_overdraft():
    l = Ledger()
    l.open("a")
    assert run(l, "withdraw a 0.01").startswith("error:")
