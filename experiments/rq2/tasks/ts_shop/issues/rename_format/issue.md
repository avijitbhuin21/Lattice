Rename `formatPrice` to `formatCents`.

In `src/money.ts`, rename the exported function `formatPrice` to `formatCents` with identical
behaviour, update every caller in the repository (including tests), and remove the old export
entirely: `money.ts` must no longer export `formatPrice`.
