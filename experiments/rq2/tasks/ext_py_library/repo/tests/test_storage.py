from datetime import date

from library import Library
from storage import load_state, save_state


def build_library() -> Library:
    lib = Library()
    lib.add_book('978-0', 'Dune', 'Frank Herbert', copies=2)
    lib.add_book('978-1', 'Neuromancer', 'William Gibson')
    lib.register_member('m1', 'Ada', 'ada@example.com')
    lib.register_member('m2', 'Bob', 'bob@example.com')
    lib.checkout('978-0', 'm1', date(2024, 1, 1))
    loan = lib.checkout('978-1', 'm2', date(2024, 1, 2))
    lib.return_book(loan.loan_id, date(2024, 1, 20))
    return lib


def test_round_trip(tmp_path):
    path = tmp_path / 'library.csv'
    save_state(build_library(), path)
    loaded = load_state(path)

    assert set(loaded.books) == {'978-0', '978-1'}
    assert loaded.books['978-0'].copies == 2
    assert set(loaded.members) == {'m1', 'm2'}
    assert len(loaded.loans) == 2
    by_id = {loan.loan_id: loan for loan in loaded.loans}
    assert by_id[1].return_date is None
    assert by_id[2].return_date == date(2024, 1, 20)
    assert by_id[2].due_date == date(2024, 1, 16)

    new_loan = loaded.checkout('978-0', 'm2', date(2024, 2, 1))
    assert new_loan.loan_id == 3


def test_save_writes_header(tmp_path):
    path = tmp_path / 'library.csv'
    save_state(build_library(), path)
    header = path.read_text(encoding='utf-8').splitlines()[0]
    assert header.startswith('type,isbn,title,author,copies')
