import pytest

from models import Ingredient, Recipe


def test_recipe_cost_for_target_servings():
    rice = Ingredient("rice", "g", 0.01)
    beans = Ingredient("beans", "g", 0.02)
    recipe = Recipe("Bowl", 2, {rice: 100, beans: 50})

    assert recipe.cost() == pytest.approx(2.0)
    assert recipe.cost(5) == pytest.approx(5.0)
    assert recipe.ingredients[rice] == 100

    with pytest.raises(ValueError, match="target_servings must be positive"):
        recipe.cost(0)
