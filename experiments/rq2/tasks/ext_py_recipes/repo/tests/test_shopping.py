from fractions import Fraction

from models import Recipe
from shopping import shopping_list


def _pancakes():
    recipe = Recipe('Pancakes', 4)
    recipe.add_ingredient('flour', 200, 'g')
    recipe.add_ingredient('milk', Fraction(1, 2), 'l')
    return recipe


def _omelette():
    recipe = Recipe('Omelette', 2)
    recipe.add_ingredient('egg', 2, 'piece')
    recipe.add_ingredient('milk', Fraction(1, 4), 'l')
    return recipe


def test_merges_same_ingredient_across_recipes():
    items = shopping_list([_pancakes(), _omelette()])
    milk = next(i for i in items if i.name == 'milk')
    assert milk.quantity == Fraction(3, 4)
    assert milk.unit == 'l'


def test_result_is_sorted_by_name():
    items = shopping_list([_pancakes(), _omelette()])
    assert [i.name for i in items] == ['egg', 'flour', 'milk']


def test_single_recipe_is_passed_through():
    items = shopping_list([_pancakes()])
    assert len(items) == 2