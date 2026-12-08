'''Turn a set of recipes into a single shopping list.'''
from models import Ingredient

__all__ = ['shopping_list']


def shopping_list(recipes, pantry=None):
    '''Aggregate the ingredients of all `recipes` into one list.

    Ingredients that share a name are merged (their units must match,
    otherwise ValueError is raised); the result is sorted by name so
    that two lists can be compared or merged deterministically.

    When `pantry` is given, every aggregated item is reduced by the
    amount the pantry holds for the same name: fully covered items are
    dropped, partially covered items keep their remainder with the
    recipe's unit.  A stocked name in a different unit raises
    ValueError.
    '''
    needed = {}
    for recipe in recipes:
        for ing in recipe.ingredients:
            if ing.name in needed:
                needed[ing.name] = needed[ing.name].add(ing)
            else:
                needed[ing.name] = Ingredient(ing.name, ing.quantity, ing.unit)
    if pantry is not None:
        for name in list(needed):
            stocked = pantry.quantity(name)
            if not stocked:
                continue
            stocked_unit = pantry.unit(name)
            if stocked_unit != needed[name].unit:
                raise ValueError(
                    f'pantry stocks {name!r} in {stocked_unit!r}, '
                    f'but the recipes need {needed[name].unit!r}'
                )
            remainder = needed[name].quantity - stocked
            if remainder > 0:
                needed[name] = Ingredient(name, remainder, needed[name].unit)
            else:
                del needed[name]
    return [needed[name] for name in sorted(needed)]