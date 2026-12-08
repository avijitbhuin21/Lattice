import pytest
from fractions import Fraction

from models import Recipe
from pantry import Pantry
from shopping import shopping_list


def _pancakes():
    recipe = Recipe('Pancakes', 4)
    recipe.add_ingredient('flour', 500, 'g')
    recipe.add_ingredient('milk', Fraction(1, 2), 'l')
    return recipe


def test_pantry_fully_covers_an_item():
    pantry = Pantry({'flour': (500, 'g')})
    items = shopping_list([_pancakes()], pantry=pantry)
    assert [i.name for i in items] == ['milk']


def test_pantry_partially_covers_an_item():
    pantry = Pantry({'flour': (200, 'g')})
    items = shopping_list([_pancakes()], pantry=pantry)
    flour = next(i for i in items if i.name == 'flour')
    assert flour.quantity == 300
    assert flour.unit == 'g'


def test_without_pantry_nothing_is_removed():
    items = shopping_list([_pancakes()])
    assert [i.name for i in items] == ['flour', 'milk']


def test_unit_mismatch_between_pantry_and_recipe_raises():
    pantry = Pantry({'milk': (2, 'cup')})
    with pytest.raises(ValueError):
        shopping_list([_pancakes()], pantry=pantry)