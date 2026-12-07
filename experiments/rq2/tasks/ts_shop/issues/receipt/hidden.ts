import { test } from "node:test";
import assert from "node:assert/strict";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";
import { receipt } from "../src/receipt.ts";

test("receipt", () => {
  const c = new Cart();
  run(c, "add A 1.20 2");
  run(c, "add B 0.50 1");
  assert.equal(receipt(c), "A x2 $2.40\nB x1 $0.50\nTOTAL $2.90");
  assert.equal(receipt(new Cart()), "TOTAL $0.00");
});
