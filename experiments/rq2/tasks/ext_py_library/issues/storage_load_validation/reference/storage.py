'''CSV persistence: save and load a whole Library from one CSV file.'''
from __future__ import annotations

import csv
from datetime import date
from pathlib import Path

from library import Library
from models import Loan

FIELDS = [
    'type', 'isbn', 'title', 'author', 'copies',
    'member_id', 'name', 'email',
    'loan_id', 'checkout_date', 'due_date', 'return_date',
]


class StorageError(Exception):
    '''Raised when a state file cannot be parsed.'''


def save_state(library: Library, path: str | Path) -> None:
    '''Write every book, member and loan to the CSV file at *path*.'''
    with open(path, 'w', newline='', encoding='utf-8') as fh:
        writer = csv.writer(fh)
        writer.writerow(FIELDS)
        for book in library.books.values():
            writer.writerow(['book', book.isbn, book.title, book.author, book.copies] + [''] * 7)
        for member in library.members.values():
            writer.writerow(
                ['member', '', '', '', '', member.member_id, member.name, member.email] + [''] * 4
            )
        for loan in library.loans:
            writer.writerow([
                'loan', loan.isbn, '', '', '', loan.member_id, '', '',
                loan.loan_id, loan.checkout_date.isoformat(), loan.due_date.isoformat(),
                loan.return_date.isoformat() if loan.return_date else '',
            ])


def load_state(path: str | Path) -> Library:
    '''Rebuild a Library from a CSV file written by :func:`save_state`.'''
    library = Library()
    with open(path, newline='', encoding='utf-8') as fh:
        reader = csv.reader(fh)
        next(reader, None)  # the header is line 1
        for line_number, row in enumerate(reader, start=2):
            _apply_row(library, row, line_number)
    return library


def _apply_row(library: Library, row: list[str], line_number: int) -> None:
    '''Parse one data row onto *library*; raise StorageError when malformed.'''
    if len(row) != len(FIELDS):
        raise StorageError(
            f'malformed line {line_number}: expected {len(FIELDS)} fields, got {len(row)}'
        )
    kind = row[0]
    try:
        if kind == 'book':
            library.add_book(row[1], row[2], row[3], int(row[4]))
        elif kind == 'member':
            library.register_member(row[5], row[6], row[7])
        elif kind == 'loan':
            loan = Loan(
                loan_id=int(row[8]),
                isbn=row[1],
                member_id=row[5],
                checkout_date=date.fromisoformat(row[9]),
                due_date=date.fromisoformat(row[10]),
                return_date=date.fromisoformat(row[11]) if row[11] else None,
            )
            library.loans.append(loan)
            library._next_loan_id = max(library._next_loan_id, loan.loan_id + 1)
        else:
            raise StorageError(f'malformed line {line_number}: unknown record type {kind!r}')
    except ValueError as exc:
        raise StorageError(f'malformed line {line_number}: {exc}') from exc
