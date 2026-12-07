import { test } from "node:test";
import assert from "node:assert/strict";
import * as money from "../src/money.ts";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";

test("formatCents replaces formatPrice", () => {
  assert.equal(money.formatCents(1205), "$12.05");
  assert.equal(money.formatCents(-5), "-$0.05");
  assert.equal("formatPrice" in money, false);
});

test("cli still formats totals", () => {
  const c = new Cart();
  run(c, "add A 1.20 2");
  assert.equal(run(c, "total"), "$2.40");
});
