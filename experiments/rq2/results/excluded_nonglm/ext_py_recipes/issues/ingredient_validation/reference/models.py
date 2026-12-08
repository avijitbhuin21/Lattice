from __future__ import annotations

from dataclasses import dataclass, field
from typing import Dict


@dataclass(frozen=True)
class Ingredient:
    name: str
    unit: str
    cost_per_unit: float = 0.0

    def __post_init__(self) -> None:
        if not self.name.strip() or not self.unit.strip():
            raise ValueError("name and unit must be non-empty")
        if self.cost_per_unit < 0:
            raise ValueError("cost_per_unit must be non-negative")


@dataclass
class Recipe:
    name: str
    servings: int
    ingredients: Dict[Ingredient, float] = field(default_factory=dict)
    tags: set[str] = field(default_factory=set)

    def scale(self, target_servings: int) -> "Recipe":
        if target_servings <= 0:
            raise ValueError("target_servings must be positive")
        factor = target_servings / self.servings
        scaled = {ingredient: amount * factor for ingredient, amount in self.ingredients.items()}
        return Recipe(
            name=self.name,
            servings=target_servings,
            ingredients=scaled,
            tags=set(self.tags),
        )

    def cost(self) -> float:
        return sum(ingredient.cost_per_unit * amount for ingredient, amount in self.ingredients.items())
