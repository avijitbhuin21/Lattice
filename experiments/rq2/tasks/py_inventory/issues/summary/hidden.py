from inventory import Inventory
from orders import Order
from report import order_summary


def test_order_summary():
    inv = Inventory()
    inv.add("A1", "apple", 120, 10)
    inv.add("B2", "bread", 350, 3)
    o = Order(inv)
    o.add_line("A1", 2)
    o.add_line("B2", 1)
    assert order_summary(o).splitlines() == ["A1 x2 = $2.40", "B2 x1 = $3.50", "TOTAL $5.90"]
