from fractions import Fraction

import pytest

from models import Ingredient, parse_ingredient


def test_gram_quantity():
    assert parse_ingredient('200 g flour') == Ingredient('flour', 200, 'g')


def test_fraction_quantity():
    assert parse_ingredient('1/2 l milk') == Ingredient('milk', Fraction(1, 2), 'l')


def test_mixed_number_quantity():
    assert parse_ingredient('1 1/2 cup oats') == Ingredient('oats', Fraction(3, 2), 'cup')


def test_decimal_quantity():
    assert parse_ingredient('1.5 kg tomatoes') == Ingredient('tomatoes', Fraction(3, 2), 'kg')


def test_multiword_name():
    assert parse_ingredient('2 tbsp olive oil') == Ingredient('olive oil', 2, 'tbsp')


def test_missing_tokens_raise():
    with pytest.raises(ValueError):
        parse_ingredient('flour')


def test_missing_unit_raises():
    with pytest.raises(ValueError):
        parse_ingredient('200 flour')