'''Turn a set of recipes into a single shopping list.'''
from models import Ingredient

__all__ = ['shopping_list']


def shopping_list(recipes):
    '''Aggregate the ingredients of all `recipes` into one list.

    Ingredients that share a name are merged (their units must match,
    otherwise ValueError is raised); the result is sorted by name so
    that two lists can be compared or merged deterministically.

    The pantry is deliberately not consulted here: subtracting what
    the cook already has at home is a separate concern.
    '''
    needed = {}
    for recipe in recipes:
        for ing in recipe.ingredients:
            if ing.name in needed:
                needed[ing.name] = needed[ing.name].add(ing)
            else:
                needed[ing.name] = Ingredient(ing.name, ing.quantity, ing.unit)
    return [needed[name] for name in sorted(needed)]