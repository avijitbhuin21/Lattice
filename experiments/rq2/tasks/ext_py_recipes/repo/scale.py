'''Scaling recipes to serve a different number of people.'''
from fractions import Fraction

from models import Ingredient, Recipe

__all__ = ['scale_recipe']


def scale_recipe(recipe, servings):
    '''Return a new Recipe that serves `servings` people.

    Every ingredient quantity is multiplied by
    servings / recipe.servings.  The input recipe is left untouched.
    Raises ValueError when the target number of servings is not
    positive.

    Example:
        >>> r = Recipe('Soup', 2)
        >>> r.add_ingredient('carrot', 300, 'g')
        >>> scale_recipe(r, 4).ingredients[0].quantity
        Fraction(600, 1)
    '''
    if servings <= 0:
        raise ValueError('servings must be positive')
    factor = Fraction(servings, recipe.servings)
    scaled = [
        Ingredient(ing.name, ing.quantity * factor, ing.unit)
        for ing in recipe.ingredients
    ]
    return Recipe(recipe.name, servings, scaled)