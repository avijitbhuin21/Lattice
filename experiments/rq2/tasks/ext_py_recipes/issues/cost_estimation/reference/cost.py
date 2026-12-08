'''Estimate what a shopping list will cost.'''
from fractions import Fraction

__all__ = ['estimate_cost']


def estimate_cost(items, prices):
    '''Total cost of `items` in cents, as an exact Fraction.

    `items` is a list of Ingredient; `prices` maps ingredient name to
    its price in cents per unit of the ingredient's own unit (any
    value Fraction() accepts).  Items whose name has no price entry
    are ignored, so an empty price book yields 0.
    '''
    total = Fraction(0)
    for item in items:
        if item.name in prices:
            total += Fraction(item.quantity) * Fraction(prices[item.name])
    return total