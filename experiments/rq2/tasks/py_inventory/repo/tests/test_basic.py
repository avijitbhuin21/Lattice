import pytest

from inventory import Inventory
from orders import Order
from report import format_cents, stock_report


def make():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    inv.add("B2", "bread", 350, 3)
    return inv


def test_add_and_get():
    inv = make()
    assert inv.get("A1").name == "apple"
    with pytest.raises(ValueError):
        inv.add("A1", "dup", 1)


def test_restock_and_remove():
    inv = make()
    inv.restock("B2", 2)
    inv.remove_stock("B2", 4)
    assert inv.get("B2").qty == 1
    with pytest.raises(ValueError):
        inv.remove_stock("B2", 5)


def test_total_value():
    assert make().total_value() == 120 * 10 + 350 * 3


def test_order_place():
    inv = make()
    o = Order(inv)
    o.add_line("A1", 2)
    o.add_line("B2", 1)
    assert o.subtotal() == 590
    assert o.place() == 590
    assert inv.get("A1").qty == 8


def test_report():
    assert format_cents(1205) == "$12.05"
    assert stock_report(make()).splitlines()[0] == "A1 apple x10 @ $1.20"
