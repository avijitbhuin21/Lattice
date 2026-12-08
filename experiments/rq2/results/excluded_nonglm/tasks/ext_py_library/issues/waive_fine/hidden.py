import pytest
from library import Library
from errors import LibraryError, LoanNotFoundError


def test_waive_fine():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)
    loan = lib.checkout("m1", "b1", today=1)
    lib.return_book(loan.loan_id, today=loan.due_on + 10)
    assert lib.calculate_fine(loan.loan_id) > 0

    lib.waive_fine(loan.loan_id)
    assert lib.calculate_fine(loan.loan_id) == 0.0


def test_waive_fine_before_return_raises():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)
    loan = lib.checkout("m1", "b1", today=1)
    with pytest.raises(LibraryError):
        lib.waive_fine(loan.loan_id)


def test_waive_fine_unknown_loan():
    lib = Library()
    with pytest.raises(LoanNotFoundError):
        lib.waive_fine(999)
