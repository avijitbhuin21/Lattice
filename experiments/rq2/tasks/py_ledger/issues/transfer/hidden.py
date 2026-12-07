import pytest

from accounts import Ledger
from cli import run
from transfers import transfer


def _l():
    l = Ledger()
    run(l, "open a")
    run(l, "open b")
    run(l, "deposit a 10.00")
    return l


def test_transfer():
    l = _l()
    transfer(l, "a", "b", 250)
    assert (l.balance("a"), l.balance("b")) == (750, 250)
    assert l.history("b")[-1] == ("deposit", 250)
    with pytest.raises(ValueError):
        transfer(l, "a", "a", 1)
    with pytest.raises(ValueError):
        transfer(l, "b", "a", 10_000)
    assert (l.balance("a"), l.balance("b")) == (750, 250)


def test_cli_transfer():
    l = _l()
    assert run(l, "transfer a b 1.50") == "ok"
    assert run(l, "balance b") == "$1.50"
    assert run(l, "transfer b a 99.00").startswith("error:")
