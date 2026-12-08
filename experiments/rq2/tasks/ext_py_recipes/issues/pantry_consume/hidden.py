import pytest
from fractions import Fraction

from pantry import Pantry


def test_consume_reduces_stock():
    pantry = Pantry({'flour': (500, 'g')})
    pantry.consume('flour', 200, 'g')
    assert pantry.quantity('flour') == Fraction(300)


def test_consume_down_to_zero_removes_entry():
    pantry = Pantry({'sugar': (100, 'g')})
    pantry.consume('sugar', 100, 'g')
    assert pantry.quantity('sugar') == 0
    assert pantry.items() == []


def test_consume_more_than_stocked_raises():
    pantry = Pantry({'flour': (100, 'g')})
    with pytest.raises(ValueError):
        pantry.consume('flour', 150, 'g')


def test_consume_unknown_item_raises():
    pantry = Pantry()
    with pytest.raises(ValueError):
        pantry.consume('salt', 1, 'tsp')


def test_consume_with_different_unit_raises():
    pantry = Pantry({'milk': (2, 'l')})
    with pytest.raises(ValueError):
        pantry.consume('milk', 1, 'cup')


def test_consume_accepts_fraction_quantity():
    pantry = Pantry({'oil': (Fraction(1), 'l')})
    pantry.consume('oil', Fraction(1, 4), 'l')
    assert pantry.quantity('oil') == Fraction(3, 4)