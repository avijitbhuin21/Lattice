'''Core library operations: catalog, members, checkouts and returns.'''
from __future__ import annotations

from datetime import date, timedelta

from fines import fine_for
from models import Book, Loan, Member

LOAN_PERIOD_DAYS = 14
MAX_BOOKS_PER_MEMBER = 5


class LibraryError(Exception):
    '''Base class for all library errors.'''


class NotFoundError(LibraryError):
    '''Raised when a book, member or loan does not exist.'''


class BookNotAvailableError(LibraryError):
    '''Raised when a book has no available copies.'''


class MemberLimitError(LibraryError):
    '''Raised when a member would exceed the loan limit.'''


class Library:
    '''In-memory library with books, members and loans.'''

    def __init__(self, loan_period_days: int = LOAN_PERIOD_DAYS) -> None:
        self.loan_period_days = loan_period_days
        self.books: dict[str, Book] = {}
        self.members: dict[str, Member] = {}
        self.loans: list[Loan] = []
        self.holds: dict[str, list[str]] = {}
        self._next_loan_id = 1

    # -- catalog --------------------------------------------------------

    def add_book(self, isbn: str, title: str, author: str, copies: int = 1) -> Book:
        '''Add copies of a title; more copies are added if it already exists.'''
        if isbn in self.books:
            self.books[isbn].copies += copies
        else:
            self.books[isbn] = Book(isbn=isbn, title=title, author=author, copies=copies)
        return self.books[isbn]

    def find_book(self, isbn: str) -> Book:
        '''Return the book with *isbn* or raise NotFoundError.'''
        try:
            return self.books[isbn]
        except KeyError:
            raise NotFoundError(f'no book with isbn {isbn!r}') from None

    def available_copies(self, isbn: str) -> int:
        '''Number of copies of *isbn* not currently on loan.'''
        book = self.find_book(isbn)
        on_loan = sum(1 for loan in self.loans if loan.isbn == isbn and loan.is_active)
        return book.copies - on_loan

    # -- members --------------------------------------------------------

    def register_member(self, member_id: str, name: str, email: str) -> Member:
        '''Register a new member; ids must be unique.'''
        if member_id in self.members:
            raise LibraryError(f'member {member_id!r} is already registered')
        member = Member(member_id=member_id, name=name, email=email)
        self.members[member_id] = member
        return member

    def find_member(self, member_id: str) -> Member:
        '''Return the member with *member_id* or raise NotFoundError.'''
        try:
            return self.members[member_id]
        except KeyError:
            raise NotFoundError(f'no member with id {member_id!r}') from None

    # -- holds ----------------------------------------------------------

    def place_hold(self, isbn: str, member_id: str) -> None:
        '''Append *member_id* to the FIFO hold queue for *isbn*.'''
        self.find_book(isbn)
        self.find_member(member_id)
        self.holds.setdefault(isbn, []).append(member_id)

    def cancel_hold(self, isbn: str, member_id: str) -> None:
        '''Remove the hold that *member_id* had on *isbn*.'''
        self.find_book(isbn)
        queue = self.holds.get(isbn, [])
        if member_id not in queue:
            raise NotFoundError(f'member {member_id!r} has no hold on {isbn!r}')
        queue.remove(member_id)

    # -- loans ----------------------------------------------------------

    def checkout(self, isbn: str, member_id: str, today: date) -> Loan:
        '''Loan one copy of *isbn* to *member_id* until the due date.'''
        self.find_book(isbn)
        self.find_member(member_id)
        queue = self.holds.get(isbn, [])
        if queue and queue[0] != member_id:
            raise BookNotAvailableError(f'{isbn!r} is on hold by another member')
        if self.available_copies(isbn) < 1:
            raise BookNotAvailableError(f'no available copies of {isbn!r}')
        if len(self.active_loans(member_id)) >= MAX_BOOKS_PER_MEMBER:
            raise MemberLimitError(
                f'member {member_id!r} already has {MAX_BOOKS_PER_MEMBER} books on loan'
            )
        loan = Loan(
            loan_id=self._next_loan_id,
            isbn=isbn,
            member_id=member_id,
            checkout_date=today,
            due_date=today + timedelta(days=self.loan_period_days),
        )
        self._next_loan_id += 1
        self.loans.append(loan)
        if queue and queue[0] == member_id:
            queue.pop(0)
        return loan

    def return_book(self, loan_id: int, today: date) -> Loan:
        '''Mark the loan *loan_id* as returned on *today*.'''
        loan = self.find_loan(loan_id)
        if not loan.is_active:
            raise LibraryError(f'loan {loan_id} was already returned')
        loan.return_date = today
        return loan

    def find_loan(self, loan_id: int) -> Loan:
        '''Return the loan with *loan_id* or raise NotFoundError.'''
        for loan in self.loans:
            if loan.loan_id == loan_id:
                return loan
        raise NotFoundError(f'no loan with id {loan_id}')

    def active_loans(self, member_id: str) -> list[Loan]:
        '''All unreturned loans of *member_id*.'''
        return [loan for loan in self.loans if loan.member_id == member_id and loan.is_active]

    def member_fines(self, member_id: str) -> float:
        '''Total fines over all returned loans of the member.'''
        self.find_member(member_id)
        return round(sum(fine_for(loan) for loan in self.loans if loan.member_id == member_id), 2)
