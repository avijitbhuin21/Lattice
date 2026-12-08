from fractions import Fraction

import pytest

from units import convert


def test_mass_conversions():
    assert convert(2, 'kg', 'g') == 2000
    assert convert(500, 'g', 'kg') == Fraction(1, 2)


def test_volume_conversions():
    assert convert(1, 'l', 'ml') == 1000
    assert convert(Fraction(3, 2), 'l', 'ml') == 1500
    assert convert(2, 'cup', 'tbsp') == 32
    assert convert(1, 'tbsp', 'tsp') == 3


def test_identical_units_always_convert():
    assert convert(5, 'pinch', 'pinch') == 5


def test_mixed_families_raise():
    with pytest.raises(ValueError):
        convert(1, 'g', 'ml')


def test_unknown_units_raise():
    with pytest.raises(ValueError):
        convert(1, 'g', 'dash')
    with pytest.raises(ValueError):
        convert(1, 'dash', 'tsp')