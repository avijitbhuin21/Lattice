import pytest

from models import Ingredient, Recipe


def test_scale_accepts_float_servings():
    rice = Ingredient("rice", "g", 0.01)
    recipe = Recipe("Rice Bowl", 2, {rice: 300})

    scaled = recipe.scale(2.5)

    assert scaled.servings == 2.5
    assert scaled.ingredients[rice] == pytest.approx(375.0)
