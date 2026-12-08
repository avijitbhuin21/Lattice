"""Hidden tests for ISBN normalization."""
import pytest

from catalog import normalize_isbn
from library import Library


def test_normalize_strips_hyphens_and_spaces():
    assert normalize_isbn("978-0-13-235088-4") == "9780132350884"
    assert normalize_isbn(" 12 34 ") == "1234"
    assert normalize_isbn("111") == "111"


def test_empty_isbn_rejected():
    with pytest.raises(ValueError, match="isbn is empty"):
        normalize_isbn("---")
    with pytest.raises(ValueError, match="isbn is empty"):
        normalize_isbn("   ")


def test_catalog_stores_normalized_isbn():
    lib = Library()
    lib.catalog.add_book("978-0-13", "Dune", "Frank Herbert")
    book = lib.catalog.get_book("978013")
    assert book.isbn == "978013"
    assert book.title == "Dune"


def test_checkout_accepts_isbn_variants():
    lib = Library()
    lib.register_member("m1", "Ada Lovelace", "ada@example.com")
    lib.catalog.add_book("978-0-13", "Dune", "Frank Herbert")
    loan = lib.checkout("m1", "978 0 13")
    assert loan.isbn == "978013"
