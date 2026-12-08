from models import Ingredient, Recipe
from planner import shopping_list


def test_shopping_list_ignores_zero_and_negative_amounts():
    sugar = Ingredient("sugar", "g")
    flour = Ingredient("flour", "g")
    r1 = Recipe("Cake", 1, {sugar: 10, flour: 100})
    r2 = Recipe("Bad Data", 1, {sugar: -10, flour: 0})

    items = shopping_list([r1, r2])

    assert items == {sugar: 10.0, flour: 100.0}
