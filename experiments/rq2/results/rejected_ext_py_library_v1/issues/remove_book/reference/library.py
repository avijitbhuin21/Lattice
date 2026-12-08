"""Library facade: members, catalog, loans and fines."""
from __future__ import annotations

from catalog import Catalog
from loans import LibraryError, LoanService
from models import Loan, Member


class Library:
    """Top-level API tying members, the catalog and loans together."""

    def __init__(self, today=None) -> None:
        self.catalog = Catalog()
        self.loans = LoanService(self.catalog, today=today)
        self._members: dict[str, Member] = {}

    def register_member(self, member_id: str, name: str, email: str) -> Member:
        """Register a new member; ids must be unique."""
        if member_id in self._members:
            raise ValueError(f"member already registered: {member_id}")
        member = Member(member_id=member_id, name=name, email=email)
        self._members[member_id] = member
        return member

    def get_member(self, member_id: str) -> Member:
        try:
            return self._members[member_id]
        except KeyError:
            raise KeyError(f"unknown member: {member_id}") from None

    def checkout(self, member_id: str, isbn: str) -> Loan:
        """Check a book out to a member."""
        self.get_member(member_id)
        return self.loans.checkout(member_id, isbn)

    def return_book(self, loan_id: int) -> Loan:
        return self.loans.return_book(loan_id)

    def remove_book(self, isbn: str) -> None:
        """Withdraw a book unless it has active loans."""
        self.catalog.get_book(isbn)
        if self.loans.active_loans_for_isbn(isbn) > 0:
            raise LibraryError(f"active loans exist for isbn: {isbn}")
        self.catalog.remove_book(isbn)

    def active_loans(self, member_id: str | None = None) -> list[Loan]:
        return self.loans.active_loans(member_id)

    def outstanding_fines(self, member_id: str) -> int:
        """Total unpaid fine cents for a member."""
        return self.loans.outstanding_fines(member_id)
