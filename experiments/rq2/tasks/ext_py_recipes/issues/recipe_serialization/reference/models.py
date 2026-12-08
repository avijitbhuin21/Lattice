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

    def add_ingredient(self, name, quantity, unit):
        '''Append one ingredient line to the recipe.'''
        self.ingredients.append(Ingredient(name, quantity, unit))

    def to_dict(self):
        '''Return a JSON-friendly dict describing this recipe.

        Quantities are rendered as ``str()`` of their Fraction, so
        ``2`` becomes '2' and ``Fraction(3, 2)`` becomes '3/2'.
        '''
        return {
            'name': self.name,
            'servings': self.servings,
            'ingredients': [
                {'name': ing.name, 'quantity': str(ing.quantity),
                 'unit': ing.unit}
                for ing in self.ingredients
            ],
        }

    @classmethod
    def from_dict(cls, data):
        '''Rebuild a Recipe from the shape produced by `to_dict`.'''
        recipe = cls(data['name'], data['servings'])
        for entry in data['ingredients']:
            recipe.add_ingredient(entry['name'], entry['quantity'],
                                  entry['unit'])
        return recipe