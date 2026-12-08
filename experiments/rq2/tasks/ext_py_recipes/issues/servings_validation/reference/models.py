'''Core data model for the recipe planner.

Ingredients carry a name, an exact quantity (Fraction) and a unit.
Recipes are named collections of ingredients meant to serve a given
number of people.

Quantities are exact rational numbers so that scaling and merging
never lose precision: '1/2' and 0.5 both store Fraction(1, 2), and
ingredients compare equal field by field.
'''
from dataclasses import dataclass, field
from fractions import Fraction

__all__ = ['Ingredient', 'Recipe']


@dataclass
class Ingredient:
    '''One line of a recipe, e.g. ``200 g flour``.'''

    name: str
    quantity: Fraction
    unit: str

    def __post_init__(self):
        self.quantity = Fraction(self.quantity)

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

    def __post_init__(self):
        if not isinstance(self.servings, int):
            raise TypeError('servings must be an int')
        if self.servings < 1:
            raise ValueError('servings must be positive')

    def add_ingredient(self, name, quantity, unit):
        '''Append one ingredient line to the recipe.'''
        self.ingredients.append(Ingredient(name, quantity, unit))