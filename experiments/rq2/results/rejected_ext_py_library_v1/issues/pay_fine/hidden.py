"""Hidden tests for fine payment."""
from datetime import date, timedelta

import pytest

from library import Library
from loans import FineError

TODAY = date(2024, 3, 1)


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


def test_pay_fine_marks_paid_and_clears_balance(env):
    lib, clock = env
    loan = lib.checkout("m1", "111")
    clock.advance(20)  # 6 days late
    lib.return_book(loan.loan_id)
    assert lib.outstanding_fines("m1") == 60
    fines = lib.loans.fines_for("m1")
    assert len(fines) == 1
    paid = lib.pay_fine(fines[0].fine_id)
    assert paid.paid is True
    assert lib.outstanding_fines("m1") == 0


def test_pay_already_paid_fine_raises(env):
    lib, clock = env
    loan = lib.checkout("m1", "111")
    clock.advance(16)  # 2 days late
    lib.return_book(loan.loan_id)
    fine_id = lib.loans.fines_for("m1")[0].fine_id
    lib.pay_fine(fine_id)
    with pytest.raises(FineError, match="fine already paid: 1"):
        lib.pay_fine(fine_id)


def test_pay_unknown_fine_raises():
    lib = Library()
    with pytest.raises(KeyError, match="unknown fine: 42"):
        lib.pay_fine(42)
