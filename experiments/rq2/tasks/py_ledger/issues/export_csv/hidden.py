from accounts import Ledger
from cli import run
from export import balances_csv


def test_balances_csv():
    l = Ledger()
    for line in ("open b", "open a", "deposit a 3.00", "deposit b 0.05"):
        run(l, line)
    assert balances_csv(l) == "name,balance\na,$3.00\nb,$0.05"
    assert run(l, "export") == balances_csv(l)
    assert balances_csv(Ledger()) == "name,balance"
