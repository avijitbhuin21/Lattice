import { test } from "node:test";
import assert from "node:assert/strict";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";

test("add replaces addItem", () => {
  const c = new Cart();
  c.add("A", 120, 2);
  c.add("A", 120, 1);
  assert.equal(c.total(), 360);
  assert.throws(() => c.add("B", 1, 0));
  assert.equal("addItem" in c, false);
});

test("cli add still works", () => {
  const c = new Cart();
  assert.equal(run(c, "add A 1.00 3"), "ok");
  assert.equal(c.total(), 300);
});
