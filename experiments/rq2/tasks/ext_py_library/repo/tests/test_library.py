from datetime import date

import pytest

from library import (
    BookNotAvailableError,
    Library,
    LibraryError,
    MemberLimitError,
    NotFoundError,
)


def make_library() -> Library:
    lib = Library()
    lib.add_book('978-0', 'Dune', 'Frank Herbert', copies=2)
    lib.add_book('978-1', 'Neuromancer', 'William Gibson')
    lib.register_member('m1', 'Ada', 'ada@example.com')
    lib.register_member('m2', 'Bob', 'bob@example.com')
    return lib


def test_checkout_sets_due_date():
    lib = make_library()
    loan = lib.checkout('978-0', 'm1', date(2024, 1, 1))
    assert loan.due_date == date(2024, 1, 15)
    assert loan.is_active
    assert loan.loan_id == 1


def test_available_copies_tracks_loans():
    lib = make_library()
    assert lib.available_copies('978-0') == 2
    lib.checkout('978-0', 'm1', date(2024, 1, 1))
    assert lib.available_copies('978-0') == 1


def test_checkout_unknown_book_or_member():
    lib = make_library()
    with pytest.raises(NotFoundError):
        lib.checkout('nope', 'm1', date(2024, 1, 1))
    with pytest.raises(NotFoundError):
        lib.checkout('978-0', 'ghost', date(2024, 1, 1))


def test_checkout_when_no_copies_left():
    lib = make_library()
    lib.checkout('978-1', 'm1', date(2024, 1, 1))
    with pytest.raises(BookNotAvailableError):
        lib.checkout('978-1', 'm2', date(2024, 1, 2))


def test_member_limit():
    lib = make_library()
    for i in range(5):
        lib.add_book(f'b{i}', f't{i}', 'a')
        lib.checkout(f'b{i}', 'm1', date(2024, 1, 1))
    with pytest.raises(MemberLimitError):
        lib.checkout('978-0', 'm1', date(2024, 1, 1))


def test_return_book_and_double_return():
    lib = make_library()
    loan = lib.checkout('978-0', 'm1', date(2024, 1, 1))
    returned = lib.return_book(loan.loan_id, date(2024, 1, 5))
    assert returned.return_date == date(2024, 1, 5)
    assert not returned.is_active
    with pytest.raises(LibraryError):
        lib.return_book(loan.loan_id, date(2024, 1, 6))


def test_return_unknown_loan():
    lib = make_library()
    with pytest.raises(NotFoundError):
        lib.return_book(99, date(2024, 1, 1))


def test_active_loans_for_member():
    lib = make_library()
    lib.checkout('978-0', 'm1', date(2024, 1, 1))
    loan2 = lib.checkout('978-1', 'm1', date(2024, 1, 2))
    assert len(lib.active_loans('m1')) == 2
    lib.return_book(loan2.loan_id, date(2024, 1, 3))
    assert len(lib.active_loans('m1')) == 1


def test_register_duplicate_member():
    lib = make_library()
    with pytest.raises(LibraryError):
        lib.register_member('m1', 'Clone', 'clone@example.com')
