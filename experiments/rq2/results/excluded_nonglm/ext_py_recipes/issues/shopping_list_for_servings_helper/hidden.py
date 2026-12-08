from models import Ingredient, Recipe
from planner import shopping_list_for_servings


def test_shopping_list_for_servings_scales_then_aggregates():
    flour = Ingredient("flour", "g")
    milk = Ingredient("milk", "ml")
    pancakes = Recipe("Pancakes", 2, {flour: 100, milk: 200})
    crepes = Recipe("Crepes", 4, {flour: 120})

    items = shopping_list_for_servings([(pancakes, 5), (crepes, 2)])

    assert items[flour] == 310
    assert items[milk] == 500
