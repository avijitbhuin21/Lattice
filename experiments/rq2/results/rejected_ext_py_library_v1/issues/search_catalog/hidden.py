"""Hidden tests for catalog search."""
import pytest

from library import Library


@pytest.fixture
def lib():
    library = Library()
    library.catalog.add_book("1", "Dune", "Frank Herbert")
    library.catalog.add_book("2", "The Dune Encyclopedia", "Willis McNelly")
    library.catalog.add_book("3", "1984", "George Orwell")
    return library


def test_search_matches_title_case_insensitive(lib):
    assert [b.isbn for b in lib.search("dune")] == ["1", "2"]


def test_search_matches_author(lib):
    assert [b.isbn for b in lib.search("herbert")] == ["1"]


def test_search_results_sorted_by_title():
    library = Library()
    library.catalog.add_book("1", "Meditations", "Marcus Aurelius")
    library.catalog.add_book("2", "Aria", "Someone")
    assert [b.title for b in library.catalog.search("a")] == ["Aria", "Meditations"]


def test_empty_query_matches_all(lib):
    assert len(lib.catalog.search("")) == 3
    assert len(lib.catalog.search("   ")) == 3


def test_whitespace_stripped(lib):
    assert [b.isbn for b in lib.catalog.search("  DUNE  ")] == ["1", "2"]


def test_no_match(lib):
    assert lib.search("zzz") == []
