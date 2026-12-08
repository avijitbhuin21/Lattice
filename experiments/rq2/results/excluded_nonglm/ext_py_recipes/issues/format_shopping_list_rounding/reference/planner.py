from __future__ import annotations

from collections import defaultdict

from models import Ingredient, Recipe


class RecipeBook:
    def __init__(self) -> None:
        self._recipes: list[Recipe] = []

    def add_recipe(self, recipe: Recipe) -> None:
        self._recipes.append(recipe)

    def all_recipes(self) -> list[Recipe]:
        return list(self._recipes)

    def find_by_tag(self, tag: str) -> list[Recipe]:
        return [recipe for recipe in self._recipes if tag in recipe.tags]


def shopping_list(recipes: list[Recipe]) -> dict[Ingredient, float]:
    totals: dict[Ingredient, float] = defaultdict(float)
    for recipe in recipes:
        for ingredient, amount in recipe.ingredients.items():
            totals[ingredient] += amount
    return dict(totals)


def _format_amount(amount: float) -> str:
    return f"{amount:.2f}".rstrip("0").rstrip(".")


def format_shopping_list(items: dict[Ingredient, float]) -> str:
    lines = []
    for ingredient in sorted(items, key=lambda i: i.name):
        amount = items[ingredient]
        lines.append(f"{ingredient.name}: {_format_amount(amount)} {ingredient.unit}")
    return "\n".join(lines)
