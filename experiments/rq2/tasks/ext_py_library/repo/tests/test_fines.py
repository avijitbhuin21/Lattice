from datetime import date

from fines import days_late, fine_for
from models import Loan


def make_loan(return_date=None, due=date(2024, 1, 15)):
    return Loan(
        loan_id=1,
        isbn='b1',
        member_id='m1',
        checkout_date=date(2024, 1, 1),
        due_date=due,
        return_date=return_date,
    )


def test_on_time_return_has_no_fine():
    assert fine_for(make_loan(return_date=date(2024, 1, 15))) == 0.0


def test_late_return_accrues_per_day():
    assert fine_for(make_loan(return_date=date(2024, 1, 18))) == 0.75


def test_active_loan_has_no_fine_yet():
    assert fine_for(make_loan()) == 0.0


def test_fine_is_capped():
    assert fine_for(make_loan(return_date=date(2025, 1, 1))) == 10.0


def test_days_late():
    assert days_late(date(2024, 1, 15), date(2024, 1, 15)) == 0
    assert days_late(date(2024, 1, 15), date(2024, 1, 20)) == 5
