import pytest

from models import Ingredient, Recipe, normalize_unit
from shopping import shopping_list


@pytest.mark.parametrize('raw,expected', [
    ('grams', 'g'), ('gram', 'g'), ('g', 'g'),
    ('kilograms', 'kg'), ('kg', 'kg'),
    ('milliliters', 'ml'), ('millilitres', 'ml'), ('ml', 'ml'),
    ('litres', 'l'), ('liters', 'l'), ('l', 'l'),
    ('teaspoons', 'tsp'), ('tsp', 'tsp'),
    ('tablespoons', 'tbsp'), ('tbsp', 'tbsp'),
    ('cups', 'cup'), ('cup', 'cup'),
    ('pieces', 'piece'),
    ('pinch', 'pinch'),
    ('handful', 'handful'),
])
def test_normalize_unit_table(raw, expected):
    assert normalize_unit(raw) == expected


def test_ingredient_stores_canonical_unit():
    assert Ingredient('flour', 1, 'grams').unit == 'g'


def test_shopping_merges_across_spellings():
    batch_a = Recipe('BatchA', 2)
    batch_a.add_ingredient('flour', 500, 'grams')
    batch_b = Recipe('BatchB', 4)
    batch_b.add_ingredient('flour', 200, 'g')
    items = shopping_list([batch_a, batch_b])
    flour = next(i for i in items if i.name == 'flour')
    assert flour.quantity == 700
    assert flour.unit == 'g'