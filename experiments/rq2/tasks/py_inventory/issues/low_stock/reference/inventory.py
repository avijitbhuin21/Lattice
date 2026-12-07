"""A tiny inventory of stock-keeping units."""
from dataclasses import dataclass


@dataclass
class Item:
    sku: str
    name: str
    price_cents: int
    qty: int = 0
    reorder_level: int = 0


class Inventory:
    def __init__(self):
        self._items: dict[str, Item] = {}

    def add(self, sku: str, name: str, price_cents: int, qty: int = 0,
            reorder_level: int = 0) -> Item:
        if sku in self._items:
            raise ValueError(f"duplicate sku {sku}")
        if reorder_level < 0:
            raise ValueError("reorder level must be non-negative")
        self._items[sku] = Item(sku, name, price_cents, qty, reorder_level)
        return self._items[sku]

    def get(self, sku: str) -> Item:
        return self._items[sku]

    def restock(self, sku: str, qty: int) -> None:
        if qty <= 0:
            raise ValueError("qty must be positive")
        self._items[sku].qty += qty

    def remove_stock(self, sku: str, qty: int) -> None:
        item = self._items[sku]
        if qty > item.qty:
            raise ValueError("insufficient stock")
        item.qty -= qty

    def total_value(self) -> int:
        return sum(i.price_cents * i.qty for i in self._items.values())

    def skus(self) -> list[str]:
        return sorted(self._items)

    def low_stock(self) -> list[str]:
        return sorted(s for s, i in self._items.items() if i.qty <= i.reorder_level)
