import { Cart } from "./cart.ts";

export type Item = { sku: string; unitCents: number; qty: number };

export function addAll(cart: Cart, items: Item[]): void {
  for (const it of items) {
    if (it.qty <= 0 || !Number.isInteger(it.qty)) {
      throw new Error("qty must be a positive integer");
    }
  }
  for (const it of items) {
    cart.addItem(it.sku, it.unitCents, it.qty);
  }
}
