"""Hidden tests for removing books from the catalog."""
from datetime import date

import pytest

from library import Library
from loans import LibraryError

TODAY = date(2024, 2, 1)


@pytest.fixture
def lib():
    library = Library(today=lambda: TODAY)
    library.register_member("m1", "Ada Lovelace", "ada@example.com")
    library.catalog.add_book("111", "Dune", "Frank Herbert")
    library.catalog.add_book("222", "1984", "George Orwell")
    return library


def test_remove_book_without_loans(lib):
    lib.remove_book("222")
    with pytest.raises(KeyError, match="unknown isbn: 222"):
        lib.catalog.get_book("222")
    assert [b.isbn for b in lib.catalog.all_books()] == ["111"]


def test_remove_book_with_active_loan_blocked(lib):
    loan = lib.checkout("m1", "111")
    with pytest.raises(LibraryError, match="active loans exist for isbn: 111"):
        lib.remove_book("111")
    assert lib.catalog.get_book("111").title == "Dune"
    lib.return_book(loan.loan_id)
    lib.remove_book("111")
    with pytest.raises(KeyError):
        lib.catalog.get_book("111")


def test_remove_unknown_book_raises(lib):
    with pytest.raises(KeyError, match="unknown isbn: 999"):
        lib.remove_book("999")


def test_catalog_remove_book_directly(lib):
    lib.catalog.remove_book("222")
    with pytest.raises(KeyError, match="unknown isbn: 222"):
        lib.catalog.remove_book("222")
