import pytest

from models import Ingredient, Recipe
from planner import RecipeBook


def test_remove_recipe_by_name_returns_removed_recipe():
    flour = Ingredient("flour", "g")
    a = Recipe("A", 1, {flour: 1})
    b = Recipe("B", 1, {flour: 2})
    dup = Recipe("A", 2, {flour: 3})
    book = RecipeBook()
    book.add_recipe(a)
    book.add_recipe(b)
    book.add_recipe(dup)

    removed = book.remove_recipe("A")
    assert removed is a
    assert [r.name for r in book.all_recipes()] == ["B", "A"]

    with pytest.raises(KeyError) as exc:
        book.remove_recipe("missing")
    assert exc.value.args == ("missing",)
