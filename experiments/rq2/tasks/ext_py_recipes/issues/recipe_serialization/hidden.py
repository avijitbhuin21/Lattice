from fractions import Fraction

from models import Recipe


def _chili():
    recipe = Recipe('Chili', 4)
    recipe.add_ingredient('beans', 2, 'cup')
    recipe.add_ingredient('tomato', Fraction(3, 2), 'kg')
    return recipe


def test_to_dict_shape():
    assert _chili().to_dict() == {
        'name': 'Chili',
        'servings': 4,
        'ingredients': [
            {'name': 'beans', 'quantity': '2', 'unit': 'cup'},
            {'name': 'tomato', 'quantity': '3/2', 'unit': 'kg'},
        ],
    }


def test_from_dict_rebuilds_the_recipe():
    recipe = _chili()
    assert Recipe.from_dict(recipe.to_dict()) == recipe


def test_from_dict_accepts_fractions_as_strings():
    data = {
        'name': 'X',
        'servings': 1,
        'ingredients': [{'name': 'salt', 'quantity': '1/4', 'unit': 'tsp'}],
    }
    assert Recipe.from_dict(data).ingredients[0].quantity == Fraction(1, 4)


def test_round_trip_of_empty_recipe():
    recipe = Recipe('Water', 1)
    assert Recipe.from_dict(recipe.to_dict()) == recipe