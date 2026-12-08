from fractions import Fraction

from cost import estimate_cost
from models import Ingredient


def test_sums_quantity_times_price():
    items = [
        Ingredient('flour', 500, 'g'),
        Ingredient('milk', Fraction(3, 2), 'l'),
    ]
    prices = {'flour': Fraction(1, 10), 'milk': 200}
    assert estimate_cost(items, prices) == 350


def test_unpriced_items_are_ignored():
    items = [Ingredient('saffron', 1, 'g'), Ingredient('flour', 100, 'g')]
    assert estimate_cost(items, {'flour': 2}) == 200


def test_empty_list_costs_nothing():
    assert estimate_cost([], {'flour': 5}) == 0


def test_price_entries_may_be_strings():
    items = [Ingredient('egg', 6, 'piece')]
    assert estimate_cost(items, {'egg': '1/2'}) == 3