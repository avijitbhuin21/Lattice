import pytest
from library import Library, LOAN_PERIOD_DAYS, STAFF_LOAN_PERIOD_DAYS
from errors import LibraryError


def test_staff_member_longer_loan_period():
    lib = Library()
    lib.add_member("m1", "Alice", member_type="staff")
    lib.add_book("b1", "Book1", "Author", copies=1)
    loan = lib.checkout("m1", "b1", today=1)
    assert loan.due_on == 1 + STAFF_LOAN_PERIOD_DAYS
    assert STAFF_LOAN_PERIOD_DAYS > LOAN_PERIOD_DAYS


def test_standard_member_default_loan_period():
    lib = Library()
    lib.add_member("m2", "Bob")
    lib.add_book("b1", "Book1", "Author", copies=1)
    loan = lib.checkout("m2", "b1", today=1)
    assert loan.due_on == 1 + LOAN_PERIOD_DAYS


def test_invalid_member_type_raises():
    lib = Library()
    with pytest.raises(LibraryError):
        lib.add_member("m3", "Carol", member_type="vip")
