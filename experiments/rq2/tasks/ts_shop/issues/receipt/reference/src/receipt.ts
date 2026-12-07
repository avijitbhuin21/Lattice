import { Cart } from "./cart.ts";
import { formatPrice } from "./money.ts";

export function receipt(cart: Cart): string {
  const lines = cart.lines.map((l) => `${l.sku} x${l.qty} ${formatPrice(l.unitCents * l.qty)}`);
  lines.push(`TOTAL ${formatPrice(cart.total())}`);
  return lines.join("\n");
}
