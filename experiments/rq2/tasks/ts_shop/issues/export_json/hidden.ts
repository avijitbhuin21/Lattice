import { test } from "node:test";
import assert from "node:assert/strict";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";
import { cartJson } from "../src/export.ts";

test("cartJson", () => {
  const c = new Cart();
  run(c, "add A 1.20 2");
  const expected = { lines: [{ sku: "A", qty: 2, amount: "$2.40" }], total: "$2.40" };
  assert.deepEqual(JSON.parse(cartJson(c)), expected);
  assert.deepEqual(JSON.parse(run(c, "json")), expected);
});
