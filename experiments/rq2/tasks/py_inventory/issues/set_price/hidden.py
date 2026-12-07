import pytest

from inventory import Inventory
from orders import Order


def test_add_rejects_bad_price():
    inv = Inventory()
    with pytest.raises(ValueError):
        inv.add("A1", "apple", 0, 1)
    with pytest.raises(ValueError):
        inv.add("A1", "apple", -5, 1)


def test_set_price():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    o = Order(inv)
    o.add_line("A1", 2)
    inv.set_price("A1", 200)
    assert inv.get("A1").price_cents == 200
    assert o.subtotal() == 400
    with pytest.raises(ValueError):
        inv.set_price("A1", 0)
