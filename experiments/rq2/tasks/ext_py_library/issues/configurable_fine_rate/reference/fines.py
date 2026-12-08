'''Fine calculation for overdue loans.'''
from __future__ import annotations

from datetime import date

from models import Loan

FINE_PER_DAY = 0.25
MAX_FINE = 10.0


def days_late(due_date: date, return_date: date) -> int:
    '''Days between the due date and the return date (0 when on time).'''
    return max((return_date - due_date).days, 0)


def fine_for(loan: Loan, per_day: float = FINE_PER_DAY) -> float:
    '''Fine in dollars for a loan; active (unreturned) loans owe nothing.'''
    if loan.return_date is None:
        return 0.0
    fine = days_late(loan.due_date, loan.return_date) * per_day
    return round(min(fine, MAX_FINE), 2)
