import pytest
from library import Library, LOAN_PERIOD_DAYS
from errors import LibraryError, LoanNotFoundError


def test_renew_loan():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)
    loan = lib.checkout("m1", "b1", today=1)
    original_due = loan.due_on

    renewed = lib.renew_loan(loan.loan_id, today=5)
    assert renewed.due_on == original_due + LOAN_PERIOD_DAYS
    assert renewed.renewed is True

    with pytest.raises(LibraryError):
        lib.renew_loan(loan.loan_id, today=6)


def test_renew_loan_overdue():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)
    loan = lib.checkout("m1", "b1", today=1)
    with pytest.raises(LibraryError):
        lib.renew_loan(loan.loan_id, today=loan.due_on + 1)


def test_renew_loan_unknown():
    lib = Library()
    with pytest.raises(LoanNotFoundError):
        lib.renew_loan(999, today=1)
