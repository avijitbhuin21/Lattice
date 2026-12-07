export type Line = { sku: string; unitCents: number; qty: number };

const MAX_QTY = 99;

export class Cart {
  lines: Line[] = [];

  addItem(sku: string, unitCents: number, qty: number): void {
    if (qty <= 0 || !Number.isInteger(qty)) {
      throw new Error("qty must be a positive integer");
    }
    const existing = this.lines.find((l) => l.sku === sku);
    if ((existing ? existing.qty : 0) + qty > MAX_QTY) {
      throw new Error("qty limit exceeded");
    }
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

  total(): number {
    return this.lines.reduce((sum, l) => sum + l.unitCents * l.qty, 0);
  }
}
