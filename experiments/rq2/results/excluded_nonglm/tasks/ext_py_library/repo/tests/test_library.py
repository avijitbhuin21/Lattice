import pytest
from library import Library, LOAN_PERIOD_DAYS, MAX_LOANS_PER_MEMBER
from errors import (
    BookNotFoundError,
    MemberNotFoundError,
    NoCopiesAvailableError,
    LoanNotFoundError,
    MemberInactiveError,
    LibraryError,
)


@pytest.fixture
def lib():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_member("m2", "Bob")
    lib.add_book("isbn1", "Dune", "Frank Herbert", copies=1)
    lib.add_book("isbn2", "Foundation", "Isaac Asimov", copies=2)
    return lib


def test_add_member_duplicate(lib):
    with pytest.raises(LibraryError):
        lib.add_member("m1", "Alice Again")


def test_add_book_increases_copies(lib):
    lib.add_book("isbn1", "Dune", "Frank Herbert", copies=2)
    assert lib.books["isbn1"].copies == 3


def test_checkout_unknown_member(lib):
    with pytest.raises(MemberNotFoundError):
        lib.checkout("nope", "isbn1", today=1)


def test_checkout_unknown_book(lib):
    with pytest.raises(BookNotFoundError):
        lib.checkout("m1", "nope", today=1)


def test_checkout_sets_due_date(lib):
    loan = lib.checkout("m1", "isbn1", today=10)
    assert loan.due_on == 10 + LOAN_PERIOD_DAYS
    assert loan.returned_on is None


def test_checkout_no_copies_available(lib):
    lib.checkout("m1", "isbn1", today=1)
    with pytest.raises(NoCopiesAvailableError):
        lib.checkout("m2", "isbn1", today=1)


def test_checkout_respects_member_limit(lib):
    lib.add_book("isbn3", "Book3", "Author", copies=1)
    lib.add_book("isbn4", "Book4", "Author", copies=1)
    lib.checkout("m1", "isbn1", today=1)
    lib.checkout("m1", "isbn2", today=1)
    lib.checkout("m1", "isbn3", today=1)
    with pytest.raises(LibraryError):
        lib.checkout("m1", "isbn4", today=1)


def test_return_book_unknown_loan(lib):
    with pytest.raises(LoanNotFoundError):
        lib.return_book(999, today=1)


def test_return_book_already_returned(lib):
    loan = lib.checkout("m1", "isbn1", today=1)
    lib.return_book(loan.loan_id, today=5)
    with pytest.raises(LibraryError):
        lib.return_book(loan.loan_id, today=6)


def test_return_book_on_time_no_fine(lib):
    loan = lib.checkout("m1", "isbn1", today=1)
    fine = lib.return_book(loan.loan_id, today=1 + LOAN_PERIOD_DAYS)
    assert fine == 0.0


def test_return_book_late_fine(lib):
    loan = lib.checkout("m1", "isbn1", today=1)
    due = loan.due_on
    fine = lib.return_book(loan.loan_id, today=due + 4)
    assert fine == pytest.approx(1.0)


def test_calculate_fine_unreturned_raises(lib):
    loan = lib.checkout("m1", "isbn1", today=1)
    with pytest.raises(LibraryError):
        lib.calculate_fine(loan.loan_id)


def test_checkout_inactive_member_raises(lib):
    lib.members["m1"].active = False
    with pytest.raises(MemberInactiveError):
        lib.checkout("m1", "isbn1", today=1)
