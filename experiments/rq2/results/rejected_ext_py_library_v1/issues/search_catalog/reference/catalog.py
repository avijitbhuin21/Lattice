"""Book catalog: storage and lookup."""
from __future__ import annotations

from models import Book


class Catalog:
    """Stores books keyed by ISBN."""

    def __init__(self) -> None:
        self._books: dict[str, Book] = {}

    def add_book(self, isbn: str, title: str, author: str, copies: int = 1) -> Book:
        """Add a book, or add `copies` more to an existing ISBN."""
        if isbn in self._books:
            self._books[isbn].copies += copies
            return self._books[isbn]
        book = Book(isbn=isbn, title=title, author=author, copies=copies)
        self._books[isbn] = book
        return book

    def get_book(self, isbn: str) -> Book:
        try:
            return self._books[isbn]
        except KeyError:
            raise KeyError(f"unknown isbn: {isbn}") from None

    def all_books(self) -> list[Book]:
        """All books sorted by title."""
        return sorted(self._books.values(), key=lambda b: b.title)

    def search(self, query: str) -> list[Book]:
        """Books whose title or author contains query, case-insensitively."""
        needle = query.strip().lower()
        return sorted(
            (b for b in self._books.values()
             if needle in b.title.lower() or needle in b.author.lower()),
            key=lambda b: b.title,
        )
