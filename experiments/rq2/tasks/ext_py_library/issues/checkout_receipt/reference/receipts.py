'''Human-readable text receipts for library transactions.'''
from __future__ import annotations

from library import Library
from models import Loan


def format_checkout_receipt(library: Library, loan: Loan) -> str:
    '''Return the printable receipt for a checkout, with a trailing newline.'''
    book = library.find_book(loan.isbn)
    member = library.find_member(loan.member_id)
    return (
        'CHECKOUT RECEIPT\n'
        f'Loan {loan.loan_id}: {book.title}\n'
        f'Member: {member.member_id} ({member.name})\n'
        f'Checked out: {loan.checkout_date.isoformat()}\n'
        f'Due: {loan.due_date.isoformat()}\n'
    )
