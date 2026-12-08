"""Core library management logic."""
import csv
from models import Member, Book, Loan
from errors import (
    LibraryError,
    BookNotFoundError,
    MemberNotFoundError,
    NoCopiesAvailableError,
    LoanNotFoundError,
    MemberInactiveError,
)

LOAN_PERIOD_DAYS = 14
FINE_PER_DAY = 0.25
MAX_LOANS_PER_MEMBER = 3


class Library:
    def __init__(self):
        self.members: dict[str, Member] = {}
        self.books: dict[str, Book] = {}
        self.loans: dict[int, Loan] = {}
        self._next_loan_id = 1

    def add_member(self, member_id: str, name: str) -> Member:
        if member_id in self.members:
            raise LibraryError(f"Member {member_id} already exists")
        member = Member(member_id, name)
        self.members[member_id] = member
        return member

    def add_book(self, isbn: str, title: str, author: str, copies: int = 1) -> Book:
        if isbn in self.books:
            self.books[isbn].copies += copies
        else:
            self.books[isbn] = Book(isbn, title, author, copies)
        return self.books[isbn]

    def _active_loans_for_member(self, member_id: str) -> list[Loan]:
        return [l for l in self.loans.values() if l.member_id == member_id and l.returned_on is None]

    def _copies_on_loan(self, isbn: str) -> int:
        return sum(1 for l in self.loans.values() if l.isbn == isbn and l.returned_on is None)

    def checkout(self, member_id: str, isbn: str, today: int) -> Loan:
        member = self.members.get(member_id)
        if member is None:
            raise MemberNotFoundError(f"Unknown member {member_id}")
        if not member.active:
            raise MemberInactiveError(f"Member {member_id} is inactive")
        book = self.books.get(isbn)
        if book is None:
            raise BookNotFoundError(f"Unknown book {isbn}")
        if len(self._active_loans_for_member(member_id)) >= MAX_LOANS_PER_MEMBER:
            raise LibraryError(f"Member {member_id} has reached the loan limit")
        if book.copies - self._copies_on_loan(isbn) <= 0:
            raise NoCopiesAvailableError(f"No copies of {isbn} available")

        loan = Loan(
            loan_id=self._next_loan_id,
            isbn=isbn,
            member_id=member_id,
            borrowed_on=today,
            due_on=today + LOAN_PERIOD_DAYS,
        )
        self.loans[loan.loan_id] = loan
        self._next_loan_id += 1
        return loan

    def return_book(self, loan_id: int, today: int) -> float:
        loan = self.loans.get(loan_id)
        if loan is None:
            raise LoanNotFoundError(f"Unknown loan {loan_id}")
        if loan.returned_on is not None:
            raise LibraryError(f"Loan {loan_id} was already returned")
        loan.returned_on = today
        return self.calculate_fine(loan_id)

    def calculate_fine(self, loan_id: int) -> float:
        loan = self.loans.get(loan_id)
        if loan is None:
            raise LoanNotFoundError(f"Unknown loan {loan_id}")
        if loan.returned_on is None:
            raise LibraryError(f"Loan {loan_id} has not been returned yet")
        days_late = loan.returned_on - loan.due_on
        if days_late <= 0:
            return 0.0
        return round(days_late * FINE_PER_DAY, 2)

    def export_loans_csv(self, path: str) -> None:
        with open(path, "w", newline="") as f:
            writer = csv.writer(f)
            writer.writerow(["loan_id", "isbn", "member_id", "borrowed_on", "due_on", "returned_on", "fine"])
            for loan in sorted(self.loans.values(), key=lambda l: l.loan_id):
                if loan.returned_on is not None:
                    fine = self.calculate_fine(loan.loan_id)
                    returned_on = loan.returned_on
                else:
                    fine = ""
                    returned_on = ""
                writer.writerow([loan.loan_id, loan.isbn, loan.member_id, loan.borrowed_on, loan.due_on, returned_on, fine])
