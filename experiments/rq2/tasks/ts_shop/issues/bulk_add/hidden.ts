import { test } from "node:test";
import assert from "node:assert/strict";
import { addAll } from "../src/bulk.ts";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";

test("addAll is atomic", () => {
  const c = new Cart();
  addAll(c, [{ sku: "A", unitCents: 100, qty: 2 }, { sku: "B", unitCents: 50, qty: 1 }]);
  assert.equal(c.total(), 250);
  assert.throws(() => addAll(c, [{ sku: "C", unitCents: 10, qty: 1 }, { sku: "D", unitCents: 1, qty: 0 }]));
  assert.equal(c.total(), 250);
});

test("cli addmany", () => {
  const c = new Cart();
  assert.equal(run(c, "addmany A:1.00:2 B:0.25:4"), "ok");
  assert.equal(run(c, "total"), "$3.00");
  assert.ok(run(c, "addmany C:1.00:0").startsWith("error:"));
  assert.equal(run(c, "total"), "$3.00");
});
