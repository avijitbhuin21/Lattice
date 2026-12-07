export type Line = { sku: string; unitCents: number; qty: number };

export class Cart {
  lines: Line[] = [];
  couponPercent = 0;

  addItem(sku: string, unitCents: number, qty: number): void {
    if (qty <= 0 || !Number.isInteger(qty)) {
      throw new Error("qty must be a positive integer");
    }
    const existing = this.lines.find((l) => l.sku === sku);
    if (existing) {
      existing.qty += qty;
    } else {
      this.lines.push({ sku, unitCents, qty });
    }
  }

  removeItem(sku: string): void {
    const before = this.lines.length;
    this.lines = this.lines.filter((l) => l.sku !== sku);
    if (this.lines.length === before) {
      throw new Error(`no such item ${sku}`);
    }
  }

  applyCoupon(percent: number): void {
    if (!Number.isInteger(percent) || percent < 0 || percent > 100) {
      throw new Error("bad coupon");
    }
    this.couponPercent = percent;
  }

  total(): number {
    const sum = this.lines.reduce((s, l) => s + l.unitCents * l.qty, 0);
    return sum - Math.floor((sum * this.couponPercent) / 100);
  }
}
