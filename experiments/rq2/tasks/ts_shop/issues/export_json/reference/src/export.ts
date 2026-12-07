import { Cart } from "./cart.ts";
import { formatPrice } from "./money.ts";

export function cartJson(cart: Cart): string {
  return JSON.stringify({
    lines: cart.lines.map((l) => ({ sku: l.sku, qty: l.qty, amount: formatPrice(l.unitCents * l.qty) })),
    total: formatPrice(cart.total()),
  });
}
