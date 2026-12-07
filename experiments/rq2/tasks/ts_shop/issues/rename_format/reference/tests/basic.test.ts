import { test } from "node:test";
import assert from "node:assert/strict";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";
import { formatCents, parsePrice } from "../src/money.ts";

test("money", () => {
  assert.equal(parsePrice("12.5"), 1250);
  assert.equal(parsePrice("3"), 300);
  assert.throws(() => parsePrice("1.234"));
  assert.equal(formatCents(1205), "$12.05");
  assert.equal(formatCents(-5), "-$0.05");
});

test("cart", () => {
  const c = new Cart();
  c.addItem("A", 120, 2);
  c.addItem("A", 120, 1);
  c.addItem("B", 50, 4);
  assert.equal(c.total(), 560);
  c.removeItem("B");
  assert.equal(c.total(), 360);
  assert.throws(() => c.removeItem("B"));
  assert.throws(() => c.addItem("C", 1, 0));
});

test("cli", () => {
  const c = new Cart();
  assert.equal(run(c, "add A 1.20 2"), "ok");
  assert.equal(run(c, "total"), "$2.40");
  assert.ok(run(c, "remove Z").startsWith("error:"));
  assert.ok(run(c, "frob").startsWith("error:"));
});
