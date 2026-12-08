from datetime import date

from library import Library
from receipts import format_checkout_receipt


def test_receipt_format():
    lib = Library()
    lib.add_book('b1', 'Dune', 'Frank Herbert')
    lib.register_member('m1', 'Ada', 'ada@example.com')
    loan = lib.checkout('b1', 'm1', date(2024, 1, 1))
    assert format_checkout_receipt(lib, loan) == (
        'CHECKOUT RECEIPT\n'
        'Loan 1: Dune\n'
        'Member: m1 (Ada)\n'
        'Checked out: 2024-01-01\n'
        'Due: 2024-01-15\n'
    )
