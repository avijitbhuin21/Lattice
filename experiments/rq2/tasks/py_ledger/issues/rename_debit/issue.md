Rename the ledger's money-movement methods.

To match accounting language, rename `Ledger.deposit` to `Ledger.credit` and `Ledger.withdraw`
to `Ledger.debit`, with identical signatures and behaviour (including error messages). History
entries keep their existing kinds (`"deposit"` / `"withdraw"`). Update every caller in the
repository. The CLI commands keep their names (`deposit`, `withdraw`). Remove the old method
names entirely: `Ledger` must no longer have `deposit` or `withdraw` attributes.
