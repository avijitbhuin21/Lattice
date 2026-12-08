"""Loan and fine management."""
from __future__ import annotations

from datetime import date, timedelta

from catalog import Catalog
from models import Fine, Loan

LOAN_PERIOD_DAYS = 14
FINE_PER_DAY_CENTS = 10
MAX_ACTIVE_LOANS = 5
MAX_RENEWALS = 2


class LibraryError(Exception):
    """Base class for library domain errors."""


class CheckoutError(LibraryError):
    """Raised when a checkout cannot be performed."""


class ReturnError(LibraryError):
    """Raised when a return cannot be performed."""


class RenewalError(LibraryError):
    """Raised when a loan cannot be renewed."""


class LoanService:
    """Checks books out and in, and tracks fines."""

    def __init__(self, catalog: Catalog, today=None) -> None:
        self._catalog = catalog
        self._today = today or date.today
        self._loans: dict[int, Loan] = {}
        self._fines: dict[int, Fine] = {}
        self._next_loan_id = 1
        self._next_fine_id = 1

    def today(self) -> date:
        """The current date (injectable for tests)."""
        return self._today()

    def active_loans_for_isbn(self, isbn: str) -> int:
        """Number of active loans for one ISBN."""
        return sum(
            1 for loan in self._loans.values()
            if loan.isbn == isbn and not loan.is_returned
        )

    def active_loans(self, member_id: str | None = None) -> list[Loan]:
        """Active loans, optionally filtered by member, by loan id."""
        loans = [l for l in self._loans.values() if not l.is_returned]
        if member_id is not None:
            loans = [l for l in loans if l.member_id == member_id]
        return sorted(loans, key=lambda l: l.loan_id)

    def overdue_loans(self) -> list[Loan]:
        """Active loans whose due date has passed."""
        today = self.today()
        return sorted(
            (l for l in self._loans.values()
             if not l.is_returned and l.due_date < today),
            key=lambda l: l.loan_id,
        )

    def fines_for(self, member_id: str) -> list[Fine]:
        """All fines for a member, by fine id."""
        return sorted(
            (f for f in self._fines.values() if f.member_id == member_id),
            key=lambda f: f.fine_id,
        )

    def outstanding_fines(self, member_id: str) -> int:
        """Total unpaid fine cents for a member."""
        return sum(f.amount_cents for f in self.fines_for(member_id) if not f.paid)

    def checkout(self, member_id: str, isbn: str) -> Loan:
        """Check a book out to a member."""
        book = self._catalog.get_book(isbn)
        if book.copies - self.active_loans_for_isbn(isbn) <= 0:
            raise CheckoutError(f"no copies available for isbn: {isbn}")
        if len(self.active_loans(member_id)) >= MAX_ACTIVE_LOANS:
            raise CheckoutError(f"member {member_id} has reached the loan limit")
        loan = Loan(
            loan_id=self._next_loan_id,
            member_id=member_id,
            isbn=isbn,
            due_date=self.today() + timedelta(days=LOAN_PERIOD_DAYS),
        )
        self._loans[loan.loan_id] = loan
        self._next_loan_id += 1
        return loan

    def return_book(self, loan_id: int) -> Loan:
        """Return a loan, creating a fine when it is late."""
        loan = self._get_loan(loan_id)
        if loan.is_returned:
            raise ReturnError(f"loan already returned: {loan_id}")
        loan.returned_date = self.today()
        days_late = (loan.returned_date - loan.due_date).days
        if days_late > 0:
            self._create_fine(loan, days_late)
        return loan

    def renew(self, loan_id: int) -> Loan:
        """Extend an active, on-time loan by another loan period."""
        loan = self._get_loan(loan_id)
        if loan.is_returned:
            raise RenewalError(f"loan already returned: {loan_id}")
        if loan.due_date < self.today():
            raise RenewalError(f"loan is overdue: {loan_id}")
        if loan.renew_count >= MAX_RENEWALS:
            raise RenewalError(f"renewal limit reached: {loan_id}")
        loan.due_date = self.today() + timedelta(days=LOAN_PERIOD_DAYS)
        loan.renew_count += 1
        return loan

    def _get_loan(self, loan_id: int) -> Loan:
        try:
            return self._loans[loan_id]
        except KeyError:
            raise KeyError(f"unknown loan: {loan_id}") from None

    def _create_fine(self, loan: Loan, days_late: int) -> Fine:
        fine = Fine(
            fine_id=self._next_fine_id,
            loan_id=loan.loan_id,
            member_id=loan.member_id,
            amount_cents=days_late * FINE_PER_DAY_CENTS,
        )
        self._fines[fine.fine_id] = fine
        self._next_fine_id += 1
        return fine
