from library import Library


def test_list_overdue_loans():
    lib = Library()
    lib.add_member("m1", "Alice")
    lib.add_book("b1", "Book1", "Author1", copies=1)
    lib.add_book("b2", "Book2", "Author2", copies=1)
    loan1 = lib.checkout("m1", "b1", today=1)  # due 15
    loan2 = lib.checkout("m1", "b2", today=2)  # due 16

    overdue = lib.list_overdue_loans(today=20)
    assert [l.loan_id for l in overdue] == [loan1.loan_id, loan2.loan_id]

    lib.return_book(loan1.loan_id, today=20)
    overdue_after = lib.list_overdue_loans(today=20)
    assert [l.loan_id for l in overdue_after] == [loan2.loan_id]

    assert lib.list_overdue_loans(today=10) == []
