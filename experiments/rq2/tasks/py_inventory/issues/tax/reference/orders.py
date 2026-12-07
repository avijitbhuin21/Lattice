"""Orders drawn against an inventory."""
from inventory import Inventory


class Order:
    def __init__(self, inv: Inventory, tax_bp: int = 0):
        if tax_bp < 0:
            raise ValueError("tax rate must be non-negative")
        self.inv = inv
        self.tax_bp = tax_bp
        self.lines: list[tuple[str, int]] = []

    def add_line(self, sku: str, qty: int) -> None:
        self.inv.get(sku)
        if qty <= 0:
            raise ValueError("qty must be positive")
        self.lines.append((sku, qty))

    def subtotal(self) -> int:
        return sum(self.inv.get(s).price_cents * q for s, q in self.lines)

    def total(self) -> int:
        amount = self.subtotal()
        return amount + amount * self.tax_bp // 10000

    def place(self) -> int:
        for s, q in self.lines:
            self.inv.remove_stock(s, q)
        return self.total()
