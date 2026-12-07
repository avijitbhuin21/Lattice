"""A tiny inventory of stock-keeping units."""
from dataclasses import dataclass


@dataclass
class Item:
    sku: str
    name: str
    price_cents: int
    qty: int = 0


def _check_price(price_cents: int) -> None:
    if not isinstance(price_cents, int) or price_cents <= 0:
        raise ValueError("price must be a positive integer")


class Inventory:
    def __init__(self):
        self._items: dict[str, Item] = {}

    def add(self, sku: str, name: str, price_cents: int, qty: int = 0) -> Item:
        if sku in self._items:
            raise ValueError(f"duplicate sku {sku}")
        _check_price(price_cents)
        self._items[sku] = Item(sku, name, price_cents, qty)
        return self._items[sku]

    def get(self, sku: str) -> Item:
        return self._items[sku]

    def set_price(self, sku: str, price_cents: int) -> None:
        _check_price(price_cents)
        self._items[sku].price_cents = price_cents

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
