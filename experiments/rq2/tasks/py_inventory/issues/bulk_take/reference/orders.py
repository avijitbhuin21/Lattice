"""Orders drawn against an inventory."""
from inventory import Inventory


class Order:
    def __init__(self, inv: Inventory):
        self.inv = inv
        self.lines: list[tuple[str, int]] = []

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
        wanted: dict[str, int] = {}
        for s, q in self.lines:
            wanted[s] = wanted.get(s, 0) + q
        self.inv.remove_many(wanted)
        return self.total()
