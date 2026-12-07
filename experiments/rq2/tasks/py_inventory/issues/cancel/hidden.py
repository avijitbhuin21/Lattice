import pytest

from inventory import Inventory
from orders import Order


def test_cancel_restores_stock():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    o = Order(inv)
    o.add_line("A1", 4)
    assert o.status == "open"
    o.place()
    assert o.status == "placed" and inv.get("A1").qty == 6
    o.cancel()
    assert o.status == "cancelled" and inv.get("A1").qty == 10


def test_invalid_transitions():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    o = Order(inv)
    o.add_line("A1", 1)
    with pytest.raises(ValueError):
        o.cancel()
    o.place()
    with pytest.raises(ValueError):
        o.place()
    o.cancel()
    with pytest.raises(ValueError):
        o.cancel()
