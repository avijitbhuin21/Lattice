'''Data classes shared across the library system.'''
from __future__ import annotations

from dataclasses import dataclass
from datetime import date


@dataclass
class Book:
    '''A catalog title with the number of owned copies.'''

    isbn: str
    title: str
    author: str
    copies: int = 1


@dataclass
class Member:
    '''A registered library member.'''

    member_id: str
    name: str
    email: str


@dataclass
class Loan:
    '''A checkout of one book copy by one member.'''

    loan_id: int
    isbn: str
    member_id: str
    checkout_date: date
    due_date: date
    return_date: date | None = None
    renewals: int = 0

    @property
    def is_active(self) -> bool:
        '''True while the loan has not been returned.'''
        return self.return_date is None
