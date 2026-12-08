'''Unit conversion for recipe quantities.'''
from fractions import Fraction

__all__ = ['convert']

# Factor that converts a unit to its family base (mass base: g,
# volume base: ml).
_TO_BASE = {
    'g': Fraction(1),
    'kg': Fraction(1000),
    'ml': Fraction(1),
    'l': Fraction(1000),
    'cup': Fraction(240),
    'tbsp': Fraction(15),
    'tsp': Fraction(5),
}

_FAMILY = {
    'g': 'mass', 'kg': 'mass',
    'ml': 'volume', 'l': 'volume',
    'cup': 'volume', 'tbsp': 'volume', 'tsp': 'volume',
}


def convert(quantity, from_unit, to_unit):
    '''Convert `quantity` between units of the same family.

    Mass units: 'g' and 'kg'.  Volume units: 'ml', 'l', 'cup' (240 ml),
    'tbsp' (15 ml) and 'tsp' (5 ml).  Returns an exact Fraction.
    Identical units are always accepted, even unknown ones; unknown
    units and mixed families raise ValueError.
    '''
    if from_unit == to_unit:
        return Fraction(quantity)
    if from_unit not in _TO_BASE or to_unit not in _TO_BASE:
        raise ValueError(f'cannot convert from {from_unit!r} to {to_unit!r}')
    if _FAMILY[from_unit] != _FAMILY[to_unit]:
        raise ValueError(f'cannot convert from {from_unit!r} to {to_unit!r}')
    return Fraction(quantity) * _TO_BASE[from_unit] / _TO_BASE[to_unit]