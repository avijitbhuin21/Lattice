from library import Library


def test_search_books():
    lib = Library()
    lib.add_book("b1", "Dune", "Frank Herbert")
    lib.add_book("b2", "Foundation", "Isaac Asimov")
    lib.add_book("b3", "Dune Messiah", "Frank Herbert")

    results = lib.search_books("dune")
    assert [b.isbn for b in results] == ["b1", "b3"]

    results_author = lib.search_books("asimov")
    assert [b.isbn for b in results_author] == ["b2"]

    assert lib.search_books("nonexistent") == []
