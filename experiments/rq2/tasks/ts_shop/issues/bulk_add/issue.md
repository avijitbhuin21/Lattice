Add bulk adding of items.

Create `src/bulk.ts` exporting `addAll(cart: Cart, items: { sku: string; unitCents: number; qty: number }[]): void`.
It adds every item using the cart's existing public method for adding one item. It is atomic:
if any item has an invalid quantity, it throws that error and the cart is left unchanged. Also
add a CLI command `addmany <sku>:<price>:<qty> ...` (one or more `sku:price:qty` triples, price
in the same format as `add`) that returns `"ok"`.
