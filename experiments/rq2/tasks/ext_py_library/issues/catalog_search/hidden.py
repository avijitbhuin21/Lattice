from library import Library


def build():
    lib = Library()
    lib.add_book('978-0', 'Dune', 'Frank Herbert')
    lib.add_book('978-1', 'Neuromancer', 'William Gibson')
    lib.add_book('978-2', 'Dune Messiah', 'Frank Herbert')
    return lib


def test_search_matches_title_case_insensitively():
    lib = build()
    results = lib.search_books('dune')
    assert [book.isbn for book in results] == ['978-0', '978-2']


def test_search_matches_author():
    lib = build()
    assert [book.isbn for book in lib.search_books('gibson')] == ['978-1']


def test_search_empty_query_returns_all_sorted_by_isbn():
    lib = build()
    assert [book.isbn for book in lib.search_books('')] == ['978-0', '978-1', '978-2']


def test_search_without_hits_returns_empty_list():
    lib = build()
    assert lib.search_books('asimov') == []
