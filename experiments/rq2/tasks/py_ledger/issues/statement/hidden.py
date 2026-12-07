import pytest

from accounts import Ledger
from cli import run
from report import statement


def test_statement():
    l = Ledger()
    for line in ("open a", "deposit a 5.00", "withdraw a 2.00"):
        run(l, line)
    assert statement(l, "a").splitlines() == ["deposit $5.00", "withdraw $2.00", "balance $3.00"]


def test_statement_empty_and_unknown():
    l = Ledger()
    l.open("b")
    assert statement(l, "b") == "balance $0.00"
    with pytest.raises(KeyError):
        statement(l, "zed")
