import csv
from library import Library


def test_export_loans_csv(tmp_path):
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author", copies=1)
    lib.add_book("b2", "Book2", "Author", copies=1)

    loan1 = lib.checkout("m1", "b1", today=1)
    lib.return_book(loan1.loan_id, today=loan1.due_on + 4)
    loan2 = lib.checkout("m1", "b2", today=1)

    out = tmp_path / "loans.csv"
    lib.export_loans_csv(str(out))

    with open(out, newline="") as f:
        rows = list(csv.reader(f))

    assert rows[0] == ["loan_id", "isbn", "member_id", "borrowed_on", "due_on", "returned_on", "fine"]
    row1 = rows[1]
    assert row1[0] == str(loan1.loan_id)
    assert row1[5] == str(loan1.due_on + 4)
    assert row1[6] == "1.0"

    row2 = rows[2]
    assert row2[0] == str(loan2.loan_id)
    assert row2[5] == ""
    assert row2[6] == ""
