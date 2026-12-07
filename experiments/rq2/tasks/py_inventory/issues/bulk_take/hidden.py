import pytest

from inventory import Inventory
from orders import Order


def _inv():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    inv.add("B2", "bread", 350, 3)
    return inv


def test_remove_many_atomic():
    inv = _inv()
    inv.remove_many({"A1": 4, "B2": 3})
    assert (inv.get("A1").qty, inv.get("B2").qty) == (6, 0)
    with pytest.raises(ValueError):
        inv.remove_many({"A1": 1, "B2": 1})
    assert inv.get("A1").qty == 6
    with pytest.raises(KeyError):
        inv.remove_many({"A1": 1, "ZZ": 1})
    assert inv.get("A1").qty == 6


def test_failed_order_leaves_stock():
    inv = _inv()
    o = Order(inv)
    o.add_line("A1", 2)
    o.add_line("B2", 9)
    with pytest.raises(ValueError):
        o.place()
    assert inv.get("A1").qty == 10
