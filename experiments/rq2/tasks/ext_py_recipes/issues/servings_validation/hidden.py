import pytest

from models import Recipe


def test_zero_servings_rejected():
    with pytest.raises(ValueError):
        Recipe('Soup', 0)


def test_negative_servings_rejected():
    with pytest.raises(ValueError):
        Recipe('Soup', -3)


def test_non_integer_servings_rejected():
    with pytest.raises(TypeError):
        Recipe('Soup', '4')


def test_valid_servings_accepted():
    assert Recipe('Soup', 2).servings == 2