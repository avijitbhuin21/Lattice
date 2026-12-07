import pytest

from accounts import Ledger
from cli import run
from money import parse_amount


def test_parse_amount():
    assert parse_amount("12.5") == 1250
    assert parse_amount("0.07") == 7
    assert parse_amount("3") == 300
    for bad in ("-1", "1.234", "abc", ""):
        with pytest.raises(ValueError):
            parse_amount(bad)


def test_ledger():
    l = Ledger()
    l.open("a")
    l.deposit("a", 500)
    l.withdraw("a", 200)
    assert l.balance("a") == 300
    assert l.history("a") == [("deposit", 500), ("withdraw", 200)]
    with pytest.raises(ValueError):
        l.withdraw("a", 301)
    with pytest.raises(ValueError):
        l.open("a")


def test_cli():
    l = Ledger()
    assert run(l, "open a") == "ok"
    assert run(l, "deposit a 12.50") == "ok"
    assert run(l, "withdraw a 2.25") == "ok"
    assert run(l, "balance a") == "$10.25"
    assert run(l, "withdraw a 99.00").startswith("error:")
    assert run(l, "balance zed").startswith("error:")
    assert run(l, "frobnicate").startswith("error:")
