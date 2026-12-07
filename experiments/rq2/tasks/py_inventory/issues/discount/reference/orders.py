"""Orders drawn against an inventory."""
from inventory import Inventory


class Order:
    def __init__(self, inv: Inventory):
        self.inv = inv
        self.lines: list[tuple[str, int]] = []
        self.discount_percent = 0

    def add_line(self, sku: str, qty: int) -> None:
        self.inv.get(sku)
        if qty <= 0:
            raise ValueError("qty must be positive")
        self.lines.append((sku, qty))

    def apply_discount(self, percent: int) -> None:
        if not 0 <= percent <= 100:
            raise ValueError("percent must be 0-100")
        self.discount_percent = percent

    def subtotal(self) -> int:
        return sum(self.inv.get(s).price_cents * q for s, q in self.lines)

    def total(self) -> int:
        sub = self.subtotal()
        return sub - sub * self.discount_percent // 100

    def place(self) -> int:
        for s, q in self.lines:
            self.inv.remove_stock(s, q)
        return self.total()
