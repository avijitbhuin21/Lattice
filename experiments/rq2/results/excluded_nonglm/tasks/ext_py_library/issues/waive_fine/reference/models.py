from dataclasses import dataclass


@dataclass
class Member:
    member_id: str
    name: str
    active: bool = True


@dataclass
class Book:
    isbn: str
    title: str
    author: str
    copies: int = 1


@dataclass
class Loan:
    loan_id: int
    isbn: str
    member_id: str
    borrowed_on: int
    due_on: int
    returned_on: int | None = None
    fine_waived: bool = False
