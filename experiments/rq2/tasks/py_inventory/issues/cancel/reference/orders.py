"""Orders drawn against an inventory."""
from inventory import Inventory


class Order:
    def __init__(self, inv: Inventory):
        self.inv = inv
        self.lines: list[tuple[str, int]] = []
        self.status = "open"

    def add_line(self, sku: str, qty: int) -> None:
        self.inv.get(sku)
        if qty <= 0:
            raise ValueError("qty must be positive")
        self.lines.append((sku, qty))

    def subtotal(self) -> int:
        return sum(self.inv.get(s).price_cents * q for s, q in self.lines)

    def total(self) -> int:
        return self.subtotal()

    def place(self) -> int:
        if self.status != "open":
            raise ValueError("order is not open")
        for s, q in self.lines:
            self.inv.remove_stock(s, q)
        self.status = "placed"
        return self.total()

    def cancel(self) -> None:
        if self.status != "placed":
            raise ValueError("only placed orders can be cancelled")
        for s, q in self.lines:
            self.inv.restock(s, q)
        self.status = "cancelled"
