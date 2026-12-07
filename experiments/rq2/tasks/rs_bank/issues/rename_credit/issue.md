Rename the bank's money-movement methods.

Rename `Bank::deposit` to `Bank::credit` and `Bank::withdraw` to `Bank::debit`, with identical
signatures, errors and behaviour. History entries keep their kinds (`"deposit"` /
`"withdraw"`). Update every caller in the crate and its tests; the CLI commands keep their names
(`deposit`, `withdraw`). Remove the old method names entirely.
