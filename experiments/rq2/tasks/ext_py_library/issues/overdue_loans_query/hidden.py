from datetime import date

from library import Library


def build():
    lib = Library()
    lib.add_book('b1', 'Dune', 'Frank Herbert', copies=5)
    lib.register_member('m1', 'Ada', 'ada@example.com')
    lib.register_member('m2', 'Bob', 'bob@example.com')
    return lib


def test_overdue_excludes_current_and_returned():
    lib = build()
    a = lib.checkout('b1', 'm1', date(2024, 1, 1))  # due 2024-01-15, still out
    b = lib.checkout('b1', 'm2', date(2024, 1, 10))  # due 2024-01-24, still out
    c = lib.checkout('b1', 'm1', date(2024, 1, 2))  # due 2024-01-16, returned
    lib.return_book(c.loan_id, date(2024, 1, 20))
    result = lib.overdue_loans(date(2024, 1, 20))
    assert [loan.loan_id for loan in result] == [a.loan_id]
    assert b not in result


def test_overdue_sorted_by_due_date_then_id():
    lib = build()
    second = lib.checkout('b1', 'm1', date(2024, 1, 2))  # due 2024-01-16, loan 1
    first = lib.checkout('b1', 'm2', date(2024, 1, 1))  # due 2024-01-15, loan 2
    result = lib.overdue_loans(date(2024, 2, 1))
    assert [loan.loan_id for loan in result] == [first.loan_id, second.loan_id]


def test_loan_due_exactly_today_is_not_overdue():
    lib = build()
    loan = lib.checkout('b1', 'm1', date(2024, 1, 1))  # due 2024-01-15
    assert lib.overdue_loans(date(2024, 1, 15)) == []
    assert [l.loan_id for l in lib.overdue_loans(date(2024, 1, 16))] == [loan.loan_id]
