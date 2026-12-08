"""Hidden tests for the loans CSV export."""
from datetime import date, timedelta

from library import Library

TODAY = date(2024, 1, 1)


class Clock:
    def __init__(self, start: date) -> None:
        self.now = start

    def __call__(self) -> date:
        return self.now

    def advance(self, days: int) -> None:
        self.now += timedelta(days=days)


def test_export_loans_csv():
    clock = Clock(TODAY)
    lib = Library(today=clock)
    lib.register_member("m1", "Ada Lovelace", "ada@example.com")
    lib.catalog.add_book("111", "Dune", "Frank Herbert")
    lib.catalog.add_book("222", "1984", "George Orwell")
    first = lib.checkout("m1", "111")
    clock.advance(3)
    lib.checkout("m1", "222")
    lib.return_book(first.loan_id)
    expected = (
        "loan_id,member_id,isbn,due_date,returned_date\n"
        "1,m1,111,2024-01-15,2024-01-04\n"
        "2,m1,222,2024-01-18,\n"
    )
    assert lib.export_loans_csv() == expected


def test_export_empty_library():
    lib = Library()
    assert lib.export_loans_csv() == "loan_id,member_id,isbn,due_date,returned_date\n"
