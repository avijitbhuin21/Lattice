import pytest
from library import Library
from errors import MemberNotFoundError


def test_total_fines_owed():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)
    lib.add_book("b2", "Book2", "Author", copies=1)

    loan1 = lib.checkout("m1", "b1", today=1)
    lib.return_book(loan1.loan_id, today=loan1.due_on + 4)  # fine 1.0

    loan2 = lib.checkout("m1", "b2", today=1)
    lib.return_book(loan2.loan_id, today=loan2.due_on + 8)  # fine 2.0

    assert lib.total_fines_owed("m1") == pytest.approx(3.0)


def test_total_fines_owed_unknown_member():
    lib = Library()
    with pytest.raises(MemberNotFoundError):
        lib.total_fines_owed("nope")


def test_total_fines_owed_unreturned_is_zero():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)
    lib.checkout("m1", "b1", today=1)
    assert lib.total_fines_owed("m1") == 0.0
