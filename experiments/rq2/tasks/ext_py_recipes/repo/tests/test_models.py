import pytest
from fractions import Fraction

from models import Ingredient, Recipe


def test_add_merges_quantities():
    flour = Ingredient('flour', 200, 'g')
    more = Ingredient('flour', 100, 'g')
    combined = flour.add(more)
    assert combined.quantity == Fraction(300)
    assert combined.unit == 'g'


def test_add_rejects_unit_mismatch():
    flour = Ingredient('flour', 200, 'g')
    butter = Ingredient('butter', 1, 'tbsp')
    with pytest.raises(ValueError):
        flour.add(butter)


def test_quantity_accepts_strings():
    assert Ingredient('sugar', '1/2', 'cup').quantity == Fraction(1, 2)


def test_recipe_holds_ingredients():
    recipe = Recipe('Pancakes', 4)
    recipe.add_ingredient('flour', 200, 'g')
    assert recipe.ingredients == [Ingredient('flour', 200, 'g')]