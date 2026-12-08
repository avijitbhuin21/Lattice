from datetime import date

import pytest

from library import BookNotAvailableError, Library, NotFoundError


def build(copies=1):
    lib = Library()
    lib.add_book('b1', 'Dune', 'Frank Herbert', copies=copies)
    lib.register_member('m1', 'Ada', 'ada@example.com')
    lib.register_member('m2', 'Bob', 'bob@example.com')
    lib.register_member('m3', 'Cid', 'cid@example.com')
    return lib


def test_hold_blocks_other_members_even_when_copies_left():
    lib = build(copies=2)
    lib.place_hold('b1', 'm1')
    with pytest.raises(BookNotAvailableError, match='hold'):
        lib.checkout('b1', 'm2', date(2024, 1, 1))


def test_front_holder_can_checkout_and_consumes_the_hold():
    lib = build()
    lib.place_hold('b1', 'm1')
    loan = lib.checkout('b1', 'm1', date(2024, 1, 1))
    assert loan.is_active
    lib.return_book(loan.loan_id, date(2024, 1, 5))
    lib.checkout('b1', 'm2', date(2024, 1, 6))  # hold consumed, anyone may borrow


def test_holds_are_served_fifo():
    lib = build()
    lib.place_hold('b1', 'm1')
    lib.place_hold('b1', 'm2')
    with pytest.raises(BookNotAvailableError):
        lib.checkout('b1', 'm3', date(2024, 1, 1))
    loan = lib.checkout('b1', 'm1', date(2024, 1, 1))  # consumes the m1 hold
    lib.return_book(loan.loan_id, date(2024, 1, 5))
    with pytest.raises(BookNotAvailableError):
        lib.checkout('b1', 'm3', date(2024, 1, 6))  # m2 is now front of the queue
    lib.checkout('b1', 'm2', date(2024, 1, 6))  # consumes the m2 hold


def test_cancel_hold_releases_the_book():
    lib = build()
    lib.place_hold('b1', 'm1')
    lib.cancel_hold('b1', 'm1')
    lib.checkout('b1', 'm2', date(2024, 1, 1))  # must not raise


def test_cancel_hold_without_hold_raises():
    lib = build()
    with pytest.raises(NotFoundError):
        lib.cancel_hold('b1', 'm1')


def test_place_hold_unknown_book_or_member():
    lib = build()
    with pytest.raises(NotFoundError):
        lib.place_hold('ghost', 'm1')
    with pytest.raises(NotFoundError):
        lib.place_hold('b1', 'ghost')
