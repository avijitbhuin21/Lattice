"""Hidden tests for loan renewals."""
from datetime import date, timedelta

import pytest

from library import Library
from loans import LOAN_PERIOD_DAYS, RenewalError

TODAY = date(2024, 5, 1)


class Clock:
    def __init__(self, start: date) -> None:
        self.now = start

    def __call__(self) -> date:
        return self.now

    def advance(self, days: int) -> None:
        self.now += timedelta(days=days)


@pytest.fixture
def env():
    clock = Clock(TODAY)
    lib = Library(today=clock)
    lib.register_member("m1", "Ada Lovelace", "ada@example.com")
    lib.catalog.add_book("111", "Dune", "Frank Herbert")
    return lib, clock


def test_renew_extends_due_date_from_today(env):
    lib, clock = env
    loan = lib.checkout("m1", "111")
    clock.advance(5)
    renewed = lib.renew(loan.loan_id)
    assert renewed.due_date == TODAY + timedelta(days=5 + LOAN_PERIOD_DAYS)
    assert renewed.renew_count == 1


def test_renew_twice_then_limit(env):
    lib, _ = env
    loan = lib.checkout("m1", "111")
    assert lib.renew(loan.loan_id).renew_count == 1
    assert lib.renew(loan.loan_id).renew_count == 2
    with pytest.raises(RenewalError, match="renewal limit reached: 1"):
        lib.renew(loan.loan_id)


def test_renew_overdue_loan_rejected(env):
    lib, clock = env
    loan = lib.checkout("m1", "111")
    clock.advance(LOAN_PERIOD_DAYS + 1)
    with pytest.raises(RenewalError, match="loan is overdue: 1"):
        lib.renew(loan.loan_id)


def test_renew_returned_loan_rejected(env):
    lib, _ = env
    loan = lib.checkout("m1", "111")
    lib.return_book(loan.loan_id)
    with pytest.raises(RenewalError, match="loan already returned: 1"):
        lib.renew(loan.loan_id)


def test_renew_unknown_loan(env):
    lib, _ = env
    with pytest.raises(KeyError, match="unknown loan: 99"):
        lib.renew(99)


def test_loanservice_renew(env):
    lib, _ = env
    loan = lib.checkout("m1", "111")
    renewed = lib.loans.renew(loan.loan_id)
    assert renewed.renew_count == 1
