import pytest

from models import Ingredient, Recipe
from planner import RecipeBook, format_shopping_list, shopping_list
from sample_data import build_sample_book


def test_scale_recipe_changes_amounts_and_servings():
    flour = Ingredient("flour", "g", 0.01)
    soup = Recipe("Soup", 2, {flour: 100})

    scaled = soup.scale(5)

    assert scaled.servings == 5
    assert scaled.ingredients[flour] == 250
    assert soup.ingredients[flour] == 100


def test_scale_requires_positive_servings():
    flour = Ingredient("flour", "g")
    soup = Recipe("Soup", 2, {flour: 100})

    with pytest.raises(ValueError, match="target_servings must be positive"):
        soup.scale(0)


def test_recipe_cost():
    flour = Ingredient("flour", "g", 0.01)
    egg = Ingredient("egg", "item", 0.5)
    omelette = Recipe("Omelette", 1, {flour: 50, egg: 2})

    assert omelette.cost() == pytest.approx(1.5)


def test_recipe_book_find_by_tag_and_copy_all():
    book = build_sample_book()

    breakfast = book.find_by_tag("breakfast")
    assert [r.name for r in breakfast] == ["Pancakes"]

    recipes = book.all_recipes()
    recipes.clear()
    assert len(book.all_recipes()) == 2


def test_shopping_list_and_formatting():
    flour = Ingredient("flour", "g")
    egg = Ingredient("egg", "item")
    a = Recipe("A", 1, {flour: 100, egg: 1})
    b = Recipe("B", 1, {flour: 50})

    items = shopping_list([a, b])

    assert items[flour] == 150
    assert items[egg] == 1
    assert format_shopping_list(items) == "egg: 1 item\nflour: 150 g"
