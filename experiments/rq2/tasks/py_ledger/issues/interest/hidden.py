import pytest

from accounts import Ledger
from cli import run
from interest import apply_interest


def test_apply_interest():
    l = Ledger()
    for line in ("open a", "open b", "open c", "deposit a 100.00", "deposit b 0.10"):
        run(l, line)
    paid = apply_interest(l, 150)
    assert paid == {"a": 150}
    assert l.balance("a") == 10150 and l.balance("b") == 10 and l.balance("c") == 0
    assert l.history("a")[-1] == ("deposit", 150)
    with pytest.raises(ValueError):
        apply_interest(l, -1)
