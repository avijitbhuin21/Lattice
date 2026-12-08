import pytest
from library import Library
from errors import MemberInactiveError, MemberNotFoundError


def test_deactivate_and_reactivate_member():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)

    lib.deactivate_member("m1")
    assert lib.members["m1"].active is False
    with pytest.raises(MemberInactiveError):
        lib.checkout("m1", "b1", today=1)

    lib.reactivate_member("m1")
    assert lib.members["m1"].active is True
    loan = lib.checkout("m1", "b1", today=1)
    assert loan is not None


def test_deactivate_unknown_member():
    lib = Library()
    with pytest.raises(MemberNotFoundError):
        lib.deactivate_member("nope")


def test_reactivate_unknown_member():
    lib = Library()
    with pytest.raises(MemberNotFoundError):
        lib.reactivate_member("nope")
