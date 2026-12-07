import pytest

from inventory import Inventory


def test_low_stock():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10, reorder_level=5)
    inv.add("B2", "bread", 350, 3, reorder_level=3)
    inv.add("C3", "cheese", 900, 0)
    assert inv.low_stock() == ["B2", "C3"]
    inv.restock("B2", 1)
    assert inv.low_stock() == ["C3"]
    assert inv.get("A1").reorder_level == 5


def test_negative_reorder_level():
    with pytest.raises(ValueError):
        Inventory().add("A1", "apple", 120, 1, reorder_level=-1)
