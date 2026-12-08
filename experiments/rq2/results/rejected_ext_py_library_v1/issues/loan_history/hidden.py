"""Hidden tests for member loan history."""
from datetime import date

import pytest

from library import Library

TODAY = date(2024, 6, 1)


@pytest.fixture
def lib():
    library = Library(today=lambda: TODAY)
    library.register_member("m1", "Ada Lovelace", "ada@example.com")
    library.register_member("m2", "Bob Doe", "bob@example.com")
    library.catalog.add_book("111", "Dune", "Frank Herbert", copies=2)
    return library


def test_history_includes_returned_and_active(lib):
    first = lib.checkout("m1", "111")
    lib.checkout("m2", "111")
    lib.return_book(first.loan_id)
    second = lib.checkout("m1", "111")
    history = lib.loan_history("m1")
    assert [l.loan_id for l in history] == [first.loan_id, second.loan_id]
    assert history[0].returned_date == TODAY
    assert history[1].returned_date is None


def test_history_excludes_other_members(lib):
    lib.checkout("m2", "111")
    assert lib.loan_history("m1") == []


def test_history_unknown_member_raises(lib):
    with pytest.raises(KeyError, match="unknown member: nope"):
        lib.loan_history("nope")
