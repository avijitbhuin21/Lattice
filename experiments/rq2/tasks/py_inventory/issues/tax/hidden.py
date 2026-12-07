import pytest

from inventory import Inventory
from orders import Order


def _inv():
    inv = Inventory()
    inv.add("B2", "bread", 350, 10)
    return inv


def test_tax_added():
    o = Order(_inv(), tax_bp=825)
    o.add_line("B2", 4)
    assert o.subtotal() == 1400
    assert o.total() == 1400 + 115
    assert o.place() == 1515


def test_default_no_tax_and_negative():
    o = Order(_inv())
    o.add_line("B2", 1)
    assert o.total() == 350
    with pytest.raises(ValueError):
        Order(_inv(), tax_bp=-1)
