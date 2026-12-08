"""Visible test suite for the library loan system."""
from datetime import date, timedelta

import pytest

from library import Library
from loans import (
    FINE_PER_DAY_CENTS,
    LOAN_PERIOD_DAYS,
    CheckoutError,
    ReturnError,
)

TODAY = date(2024, 1, 1)


class Clock:
    """Mutable fake clock so tests can let time pass."""

    def __init__(self, start: date) -> None:
        self.now = start

    def __call__(self) -> date:
        return self.now

    def advance(self, days: int) -> None:
        self.now += timedelta(days=days)


@pytest.fixture
def clock() -> Clock:
    return Clock(TODAY)


@pytest.fixture
def lib(clock: Clock) -> Library:
    library = Library(today=clock)
    library.register_member("m1", "Ada Lovelace", "ada@example.com")
    library.register_member("m2", "Bob Doe", "bob@example.com")
    library.catalog.add_book("111", "Dune", "Frank Herbert", copies=2)
    library.catalog.add_book("222", "1984", "George Orwell")
    return library


def test_register_and_get_member(lib: Library) -> None:
    member = lib.get_member("m1")
    assert member.name == "Ada Lovelace"
    with pytest.raises(KeyError, match="unknown member: nope"):
        lib.get_member("nope")


def test_duplicate_member_rejected(lib: Library) -> None:
    with pytest.raises(ValueError, match="member already registered: m1"):
        lib.register_member("m1", "Other", "other@example.com")


def test_checkout_sets_due_date(lib: Library) -> None:
    loan = lib.checkout("m1", "111")
    assert loan.member_id == "m1"
    assert loan.isbn == "111"
    assert loan.due_date == TODAY + timedelta(days=LOAN_PERIOD_DAYS)
    assert loan.returned_date is None


def test_checkout_unknown_member_or_isbn(lib: Library) -> None:
    with pytest.raises(KeyError, match="unknown member: nope"):
        lib.checkout("nope", "111")
    with pytest.raises(KeyError, match="unknown isbn: 999"):
        lib.checkout("m1", "999")


def test_no_copies_available(lib: Library) -> None:
    lib.checkout("m1", "222")
    with pytest.raises(CheckoutError, match="no copies available for isbn: 222"):
        lib.checkout("m2", "222")


def test_loan_limit(lib: Library) -> None:
    for i in range(5):
        lib.catalog.add_book(f"b{i}", f"Book {i}", "Author")
        lib.checkout("m1", f"b{i}")
    with pytest.raises(CheckoutError, match="has reached the loan limit"):
        lib.checkout("m1", "111")


def test_return_on_time_no_fine(lib: Library) -> None:
    loan = lib.checkout("m1", "111")
    returned = lib.return_book(loan.loan_id)
    assert returned.returned_date == TODAY
    assert lib.outstanding_fines("m1") == 0


def test_late_return_creates_fine(lib: Library, clock: Clock) -> None:
    loan = lib.checkout("m1", "111")
    clock.advance(LOAN_PERIOD_DAYS + 3)  # 3 days late
    lib.return_book(loan.loan_id)
    assert lib.outstanding_fines("m1") == 3 * FINE_PER_DAY_CENTS
    fines = lib.loans.fines_for("m1")
    assert len(fines) == 1
    assert fines[0].loan_id == loan.loan_id
    assert fines[0].paid is False


def test_double_return_rejected(lib: Library) -> None:
    loan = lib.checkout("m1", "111")
    lib.return_book(loan.loan_id)
    with pytest.raises(ReturnError, match="loan already returned: 1"):
        lib.return_book(loan.loan_id)


def test_return_unknown_loan(lib: Library) -> None:
    with pytest.raises(KeyError, match="unknown loan: 42"):
        lib.return_book(42)


def test_active_and_overdue_loans(lib: Library, clock: Clock) -> None:
    l1 = lib.checkout("m1", "111")
    l2 = lib.checkout("m2", "222")
    assert [l.loan_id for l in lib.active_loans()] == [l1.loan_id, l2.loan_id]
    assert [l.loan_id for l in lib.active_loans("m2")] == [l2.loan_id]
    assert lib.overdue_loans() == []
    clock.advance(LOAN_PERIOD_DAYS + 1)
    assert [l.loan_id for l in lib.overdue_loans()] == [l1.loan_id, l2.loan_id]


def test_catalog_add_and_all_books(lib: Library) -> None:
    lib.catalog.add_book("111", "Dune", "Frank Herbert")  # +1 copy
    assert lib.catalog.get_book("111").copies == 3
    titles = [b.title for b in lib.catalog.all_books()]
    assert titles == ["1984", "Dune"]
