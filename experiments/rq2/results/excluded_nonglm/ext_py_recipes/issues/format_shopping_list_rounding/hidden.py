from models import Ingredient
from planner import format_shopping_list


def test_format_shopping_list_rounds_to_two_decimals():
    milk = Ingredient("milk", "l")
    salt = Ingredient("salt", "g")
    text = format_shopping_list({milk: 2.345, salt: 0.3333})
    assert text == "milk: 2.35 l\nsalt: 0.33 g"
