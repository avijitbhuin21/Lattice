from fractions import Fraction

from pantry import Pantry


def test_add_accumulates():
    pantry = Pantry()
    pantry.add('flour', 500, 'g')
    pantry.add('flour', 250, 'g')
    assert pantry.quantity('flour') == Fraction(750)


def test_initial_stock():
    pantry = Pantry({'sugar': (100, 'g')})
    assert pantry.quantity('sugar') == 100


def test_missing_item_reads_as_zero():
    pantry = Pantry()
    assert pantry.quantity('salt') == 0


def test_unit_reports_stored_unit():
    pantry = Pantry({'milk': (2, 'l')})
    assert pantry.unit('milk') == 'l'
    assert pantry.unit('salt') is None


def test_items_lists_stock():
    pantry = Pantry({'flour': (100, 'g')})
    assert [i.name for i in pantry.items()] == ['flour']