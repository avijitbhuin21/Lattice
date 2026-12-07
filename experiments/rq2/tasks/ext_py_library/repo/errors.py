class LibraryError(Exception):
    """Base class for all library-related errors."""


class BookNotFoundError(LibraryError):
    pass


class MemberNotFoundError(LibraryError):
    pass


class NoCopiesAvailableError(LibraryError):
    pass


class LoanNotFoundError(LibraryError):
    pass


class MemberInactiveError(LibraryError):
    pass
