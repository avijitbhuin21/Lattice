from models import Ingredient, Recipe
from planner import RecipeBook


def test_find_by_tag_is_case_insensitive_and_strips_input():
    flour = Ingredient("flour", "g")
    r1 = Recipe("Pancakes", 2, {flour: 100}, tags={"breakfast", "Sweet"})
    r2 = Recipe("Salad", 1, {flour: 1}, tags={"Lunch"})
    r3 = Recipe("Toast", 1, {flour: 50}, tags={"Breakfast"})

    book = RecipeBook()
    book.add_recipe(r1)
    book.add_recipe(r2)
    book.add_recipe(r3)

    matches = book.find_by_tag("  BREAKFAST ")
    assert [r.name for r in matches] == ["Pancakes", "Toast"]
