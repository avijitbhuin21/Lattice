Feature: printable checkout receipts for the self-service kiosk. Create a new module receipts.py with `format_checkout_receipt(library: Library, loan: Loan) -> str`. Look up the book and the member of the loan in `library` and return exactly this text (lines joined by newlines, with one trailing newline):

CHECKOUT RECEIPT
Loan <loan_id>: <book title>
Member: <member_id> (<member name>)
Checked out: <checkout_date as YYYY-MM-DD>
Due: <due_date as YYYY-MM-DD>

Dates are formatted with `date.isoformat()`. No existing file needs to change.
