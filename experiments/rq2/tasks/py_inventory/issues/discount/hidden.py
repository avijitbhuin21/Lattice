import pytest

from inventory import Inventory
from orders import Order


def _order():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    o = Order(inv)
    o.add_line("A1", 5)
    return o


def test_discount_applies():
    o = _order()
    o.apply_discount(15)
    assert o.total() == 600 - 90
    o.apply_discount(33)
    assert o.total() == 600 - 198
    assert o.place() == 402


def test_discount_range():
    o = _order()
    with pytest.raises(ValueError):
        o.apply_discount(101)
    with pytest.raises(ValueError):
        o.apply_discount(-1)
    o.apply_discount(0)
    assert o.total() == 600
