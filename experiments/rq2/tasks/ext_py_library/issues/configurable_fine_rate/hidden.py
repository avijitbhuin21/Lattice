from datetime import date

from fines import fine_for
from library import Library


def build(**kwargs):
    lib = Library(**kwargs)
    lib.add_book('b1', 'Dune', 'Frank Herbert')
    lib.register_member('m1', 'Ada', 'ada@example.com')
    return lib


def late_loan(lib):
    loan = lib.checkout('b1', 'm1', date(2024, 1, 1))  # due 2024-01-15
    lib.return_book(loan.loan_id, date(2024, 1, 18))  # 3 days late
    return loan


def test_default_rate_is_unchanged():
    lib = build()
    late_loan(lib)
    assert lib.member_fines('m1') == 0.75


def test_custom_rate_used_by_member_fines():
    lib = build(fine_per_day=0.5)
    late_loan(lib)
    assert lib.member_fines('m1') == 1.5


def test_custom_rate_accepted_by_fine_for():
    lib = build()
    loan = late_loan(lib)
    assert fine_for(loan, per_day=0.5) == 1.5
    assert fine_for(loan) == 0.75
