"""Hidden tests for the per-loan fine cap."""
from datetime import date, timedelta

from library import Library

TODAY = date(2024, 4, 1)


class Clock:
    def __init__(self, start: date) -> None:
        self.now = start

    def __call__(self) -> date:
        return self.now

    def advance(self, days: int) -> None:
        self.now += timedelta(days=days)


def test_fine_capped_at_configured_amount():
    clock = Clock(TODAY)
    lib = Library(today=clock, fine_cap_cents=500)
    lib.register_member("m1", "Ada Lovelace", "ada@example.com")
    lib.catalog.add_book("111", "Dune", "Frank Herbert")
    loan = lib.checkout("m1", "111")
    clock.advance(100)  # 86 days late -> 860 cents uncapped
    lib.return_book(loan.loan_id)
    assert lib.outstanding_fines("m1") == 500


def test_no_cap_by_default():
    clock = Clock(TODAY)
    lib = Library(today=clock)
    lib.register_member("m1", "Ada Lovelace", "ada@example.com")
    lib.catalog.add_book("111", "Dune", "Frank Herbert")
    loan = lib.checkout("m1", "111")
    clock.advance(20)  # 6 days late -> 60 cents
    lib.return_book(loan.loan_id)
    assert lib.outstanding_fines("m1") == 60


def test_cap_passed_through_loan_service():
    clock = Clock(TODAY)
    lib = Library(today=clock, fine_cap_cents=25)
    lib.register_member("m1", "Ada Lovelace", "ada@example.com")
    lib.catalog.add_book("111", "Dune", "Frank Herbert")
    loan = lib.checkout("m1", "111")
    clock.advance(17)  # 3 days late -> 30 -> capped at 25
    lib.return_book(loan.loan_id)
    assert lib.loans.fines_for("m1")[0].amount_cents == 25
