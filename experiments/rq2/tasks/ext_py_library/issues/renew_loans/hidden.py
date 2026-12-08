from datetime import date

import pytest

from library import Library, LibraryError, NotFoundError


def build():
    lib = Library()
    lib.add_book('b1', 'Dune', 'Frank Herbert')
    lib.register_member('m1', 'Ada', 'ada@example.com')
    return lib


def test_renew_extends_due_date():
    lib = build()
    loan = lib.checkout('b1', 'm1', date(2024, 3, 1))
    renewed = lib.renew_loan(loan.loan_id)
    assert renewed.due_date == date(2024, 3, 29)
    assert renewed.checkout_date == date(2024, 3, 1)
    assert renewed.renewals == 1


def test_renew_twice_then_limit():
    lib = build()
    loan = lib.checkout('b1', 'm1', date(2024, 3, 1))
    lib.renew_loan(loan.loan_id)
    lib.renew_loan(loan.loan_id)
    assert loan.renewals == 2
    with pytest.raises(LibraryError, match='renewal limit'):
        lib.renew_loan(loan.loan_id)


def test_renew_returned_loan_raises():
    lib = build()
    loan = lib.checkout('b1', 'm1', date(2024, 3, 1))
    lib.return_book(loan.loan_id, date(2024, 3, 5))
    with pytest.raises(LibraryError, match='not active'):
        lib.renew_loan(loan.loan_id)


def test_renew_unknown_loan_raises():
    lib = build()
    with pytest.raises(NotFoundError):
        lib.renew_loan(42)
