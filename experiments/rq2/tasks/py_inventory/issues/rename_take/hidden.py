import pytest

from inventory import Inventory
from orders import Order


def test_take_replaces_remove_stock():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    inv.take("A1", 3)
    assert inv.get("A1").qty == 7
    with pytest.raises(ValueError):
        inv.take("A1", 8)
    assert not hasattr(inv, "remove_stock")


def test_order_uses_take():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    o = Order(inv)
    o.add_line("A1", 2)
    o.place()
    assert inv.get("A1").qty == 8
