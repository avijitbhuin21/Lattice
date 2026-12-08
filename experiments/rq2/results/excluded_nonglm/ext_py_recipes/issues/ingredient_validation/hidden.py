import pytest

from models import Ingredient


def test_ingredient_validation():
    with pytest.raises(ValueError, match="name and unit must be non-empty"):
        Ingredient("", "g")
    with pytest.raises(ValueError, match="name and unit must be non-empty"):
        Ingredient("salt", "   ")
    with pytest.raises(ValueError, match="cost_per_unit must be non-negative"):
        Ingredient("salt", "g", -0.1)

    ok = Ingredient(" salt ", " g ", 0.0)
    assert ok.name == " salt "
    assert ok.unit == " g "
