"""Data models for the library loan system."""
from __future__ import annotations

from dataclasses import dataclass
from datetime import date


@dataclass
class Member:
    member_id: str
    name: str
    email: str


@dataclass
class Book:
    isbn: str
    title: str
    author: str
    copies: int = 1


@dataclass
class Loan:
    loan_id: int
    member_id: str
    isbn: str
    due_date: date
    returned_date: date | None = None
    renew_count: int = 0

    @property
    def is_returned(self) -> bool:
        return self.returned_date is not None


@dataclass
class Fine:
    fine_id: int
    loan_id: int
    member_id: str
    amount_cents: int
    paid: bool = False
