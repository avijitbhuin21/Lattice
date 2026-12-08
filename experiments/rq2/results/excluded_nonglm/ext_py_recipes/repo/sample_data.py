from models import Ingredient, Recipe
from planner import RecipeBook


def build_sample_book() -> RecipeBook:
    flour = Ingredient("flour", "g", 0.01)
    egg = Ingredient("egg", "item", 0.3)
    milk = Ingredient("milk", "ml", 0.002)
    tomato = Ingredient("tomato", "item", 0.5)
    pasta = Ingredient("pasta", "g", 0.008)

    pancakes = Recipe(
        name="Pancakes",
        servings=2,
        ingredients={flour: 200, egg: 2, milk: 300},
        tags={"breakfast", "sweet"},
    )
    pasta_meal = Recipe(
        name="Tomato Pasta",
        servings=3,
        ingredients={pasta: 300, tomato: 4},
        tags={"dinner", "vegetarian"},
    )

    book = RecipeBook()
    book.add_recipe(pancakes)
    book.add_recipe(pasta_meal)
    return book
