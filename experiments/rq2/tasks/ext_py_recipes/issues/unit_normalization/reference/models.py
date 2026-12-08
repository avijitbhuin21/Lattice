'''Core data model for the recipe planner.

Ingredients carry a name, an exact quantity (Fraction) and a unit.
Recipes are named collections of ingredients meant to serve a given
number of people.

Quantities are exact rational numbers so that scaling and merging
never lose precision: '1/2' and 0.5 both store Fraction(1, 2), and
ingredients compare equal field by field.

Unit spellings are canonicalised on construction, so 'grams' and 'g'
are the same unit everywhere in the app.
'''
from dataclasses import dataclass, field
from fractions import Fraction

__all__ = ['Ingredient', 'Recipe', 'normalize_unit']

# Spelling variants mapped to the canonical unit name.
UNIT_ALIASES = {
    'grams': 'g', 'gram': 'g', 'g': 'g',
    'kilograms': 'kg', 'kilogram': 'kg', 'kg': 'kg',
    'milliliters': 'ml', 'milliliter': 'ml',
    'millilitres': 'ml', 'millilitre': 'ml', 'ml': 'ml',
    'liters': 'l', 'liter': 'l', 'litres': 'l', 'litre': 'l', 'l': 'l',
    'teaspoons': 'tsp', 'teaspoon': 'tsp', 'tsp': 'tsp',
    'tablespoons': 'tbsp', 'tablespoon': 'tbsp', 'tbsp': 'tbsp',
    'cups': 'cup', 'cup': 'cup',
    'pieces': 'piece', 'piece': 'piece',
}


def normalize_unit(unit):
    '''Return the canonical name for `unit` (unknown units pass through).'''
    return UNIT_ALIASES.get(unit, unit)


@dataclass
class Ingredient:
    '''One line of a recipe, e.g. ``200 g flour``.'''

    name: str
    quantity: Fraction
    unit: str

    def __post_init__(self):
        self.quantity = Fraction(self.quantity)
        self.unit = normalize_unit(self.unit)

    def add(self, other):
        '''Return the sum of two ingredients with the same unit.'''
        if self.unit != other.unit:
            raise ValueError(f'cannot add {other.unit!r} to {self.unit!r}')
        return Ingredient(self.name, self.quantity + other.quantity, self.unit)


@dataclass
class Recipe:
    '''A dish: a name, the number of people it serves and its ingredients.

    The ingredient list is a plain list; `add_ingredient` is the
    intended way to extend it.
    '''

    name: str
    servings: int
    ingredients: list = field(default_factory=list)

    def add_ingredient(self, name, quantity, unit):
        '''Append one ingredient line to the recipe.'''
        self.ingredients.append(Ingredient(name, quantity, unit))