import { Cart } from "./cart.ts";
import { cartJson } from "./export.ts";
import { formatPrice, parsePrice } from "./money.ts";

export function run(cart: Cart, line: string): string {
  const [cmd, ...args] = line.trim().split(/\s+/);
  try {
    if (cmd === "add" && args.length === 3) {
      cart.addItem(args[0], parsePrice(args[1]), Number(args[2]));
      return "ok";
    }
    if (cmd === "remove" && args.length === 1) {
      cart.removeItem(args[0]);
      return "ok";
    }
    if (cmd === "total" && args.length === 0) {
      return formatPrice(cart.total());
    }
    if (cmd === "json" && args.length === 0) {
      return cartJson(cart);
    }
  } catch (e) {
    return `error: ${(e as Error).message}`;
  }
  return `error: unknown command ${line}`;
}
