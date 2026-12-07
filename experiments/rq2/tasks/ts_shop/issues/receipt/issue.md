Add a receipt.

Create `src/receipt.ts` exporting `receipt(cart: Cart): string`. One line per cart line in
insertion order, `"<sku> x<qty> <line total>"`, then a final line `"TOTAL <cart total>"`. Amounts
use the repository's existing cents formatter (for example `$2.40`). Lines are joined with `\n`
and there is no trailing newline. An empty cart gives `"TOTAL $0.00"`.
