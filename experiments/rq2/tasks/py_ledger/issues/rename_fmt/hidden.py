import money
from accounts import Ledger
from cli import run


def test_format_cents():
    assert money.format_cents(1025) == "$10.25"
    assert money.format_cents(-5) == "-$0.05"
    assert not hasattr(money, "fmt")


def test_cli_still_formats():
    l = Ledger()
    run(l, "open a")
    run(l, "deposit a 3.10")
    assert run(l, "balance a") == "$3.10"
