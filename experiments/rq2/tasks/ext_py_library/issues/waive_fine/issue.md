Add a `fine_waived: bool = False` field to the `Loan` dataclass in models.py. Add a method `Library.waive_fine(self, loan_id: int) -> None` in library.py that:
- Raises `LoanNotFoundError` if `loan_id` is unknown.
- Raises `LibraryError('Loan {loan_id} has not been returned yet')` if the loan hasn't been returned yet.
- Otherwise sets `loan.fine_waived = True`.
Also update `Library.calculate_fine` so that it returns `0.0` whenever `loan.fine_waived` is `True`, regardless of how late the return was.
