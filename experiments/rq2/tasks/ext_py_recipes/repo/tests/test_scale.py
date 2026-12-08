import pytest
from fractions import Fraction

from models import Recipe
from scale import scale_recipe


def _pancakes():
    recipe = Recipe('Pancakes', 4)
    recipe.add_ingredient('flour', 200, 'g')
    recipe.add_ingredient('milk', Fraction(1, 2), 'l')
    return recipe


def test_scale_up_doubles_quantities():
    big = scale_recipe(_pancakes(), 8)
    assert big.servings == 8
    assert big.ingredients[0].quantity == Fraction(400)
    assert big.ingredients[1].quantity == Fraction(1)


def test_scale_down_halves_quantities():
    small = scale_recipe(_pancakes(), 2)
    assert small.ingredients[0].quantity == Fraction(100)
    assert small.ingredients[1].quantity == Fraction(1, 4)


def test_original_recipe_is_untouched():
    recipe = _pancakes()
    scale_recipe(recipe, 8)
    assert recipe.servings == 4
    assert recipe.ingredients[0].quantity == Fraction(200)


def test_scale_rejects_nonpositive_servings():
    with pytest.raises(ValueError):
        scale_recipe(_pancakes(), 0)