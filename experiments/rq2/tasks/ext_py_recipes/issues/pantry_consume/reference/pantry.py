'''The pantry: ingredients the cook already has at home.

The stock is keyed by ingredient name and every name keeps exactly one
unit, so amounts of the same name can be merged with Ingredient.add.
'''
from fractions import Fraction

from models import Ingredient

__all__ = ['Pantry']


class Pantry:
    '''Stock of ingredients, keyed by name (one unit per name).'''

    def __init__(self, stock=None):
        '''`stock` optionally maps name -> (quantity, unit).'''
        self._stock = {}
        if stock:
            for name, (quantity, unit) in stock.items():
                self.add(name, quantity, unit)

    def add(self, name, quantity, unit):
        '''Add `quantity` `unit`s of `name` to the stock.

        Stocking a name that is already present in a different unit
        raises ValueError (via Ingredient.add).
        '''
        item = Ingredient(name, quantity, unit)
        if name in self._stock:
            self._stock[name] = self._stock[name].add(item)
        else:
            self._stock[name] = item

    def consume(self, name, quantity, unit):
        '''Remove `quantity` `unit`s of `name` from the stock.

        Raises ValueError when the item is unknown, when it is stocked
        in a different unit, or when less is stocked than requested.
        The entry is removed entirely once it is used up.
        '''
        if name not in self._stock:
            raise ValueError(f'pantry has no {name!r}')
        item = self._stock[name]
        if item.unit != unit:
            raise ValueError(
                f'{name!r} is stocked in {item.unit!r}, not {unit!r}'
            )
        amount = Fraction(quantity)
        if amount > item.quantity:
            raise ValueError(
                f'pantry has only {item.quantity} {item.unit} of {name!r}'
            )
        remaining = item.quantity - amount
        if remaining > 0:
            self._stock[name] = Ingredient(name, remaining, unit)
        else:
            del self._stock[name]

    def quantity(self, name):
        '''Amount of `name` currently stocked (0 if it is missing).'''
        item = self._stock.get(name)
        return item.quantity if item else Fraction(0)

    def unit(self, name):
        '''Unit `name` is stocked in (None if it is missing).'''
        item = self._stock.get(name)
        return item.unit if item else None

    def items(self):
        '''All stocked ingredients as a list of Ingredient.'''
        return list(self._stock.values())