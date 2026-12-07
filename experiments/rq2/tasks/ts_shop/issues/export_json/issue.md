Add a JSON export of the cart.

Create `src/export.ts` exporting `cartJson(cart: Cart): string`, returning
`JSON.stringify({ lines: [...], total: "<formatted total>" })` where each line is
`{ "sku": ..., "qty": ..., "amount": "<formatted line total>" }` in insertion order. Amounts use
the repository's existing cents formatter (for example `"$2.40"`). Add a CLI command `json` that
returns the same string.
