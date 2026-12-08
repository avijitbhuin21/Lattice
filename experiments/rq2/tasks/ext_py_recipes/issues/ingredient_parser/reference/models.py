'''Core data model for the recipe planner.

Ingredients carry a name, an exact quantity (Fraction) and a unit.
Recipes are named collections of ingredients meant to serve a given
number of people.

Quantities are exact rational numbers so that scaling and merging
never lose precision: '1/2' and 0.5 both store Fraction(1, 2), and
ingredients compare equal field by field.
'''
import re
from dataclasses import dataclass, field
from fractions import Fraction

__all__ = ['Ingredient', 'Recipe', 'parse_ingredient']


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


_NUMBER_RE = re.compile(r'^\d+(?:\.\d+)?(?:/\d+)?$')


def parse_ingredient(text):
    '''Parse strings such as ``'200 g flour'`` or ``'1 1/2 cup oats'``.

    One or two leading tokens form the quantity (a two-token form like
    '1 1/2' is a mixed number, e.g. 1 + 1/2 = Fraction(3, 2)), the
    next token is the unit, and everything after it is the ingredient
    name, kept verbatim.  Raises ValueError when the layout does not
    match.
    '''
    parts = text.strip().split()
    if len(parts) < 3:
        raise ValueError(f'cannot parse ingredient: {text!r}')
    quantity_tokens = []
    index = 0
    while index < len(parts) and _NUMBER_RE.match(parts[index]):
        quantity_tokens.append(parts[index])
        index += 1
    if not 1 <= len(quantity_tokens) <= 2 or len(parts) - index < 2:
        raise ValueError(f'cannot parse ingredient: {text!r}')
    unit = parts[index]
    name = ' '.join(parts[index + 1:])
    try:
        quantity = sum(Fraction(token) for token in quantity_tokens)
    except ValueError:
        raise ValueError(f'cannot parse ingredient: {text!r}') from None
    return Ingredient(name, quantity, unit)