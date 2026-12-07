import pytest

from accounts import Ledger
from cli import run


def test_close():
    l = Ledger()
    run(l, "open a")
    run(l, "open b")
    run(l, "deposit b 1.00")
    l.close("a")
    assert l.names() == ["b"]
    with pytest.raises(KeyError):
        l.balance("a")
    with pytest.raises(ValueError):
        l.close("b")


def test_cli_close():
    l = Ledger()
    run(l, "open a")
    assert run(l, "close a") == "ok"
    assert run(l, "balance a").startswith("error:")
