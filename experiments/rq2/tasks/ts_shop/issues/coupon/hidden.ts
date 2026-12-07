import { test } from "node:test";
import assert from "node:assert/strict";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";

test("coupon discounts the total", () => {
  const c = new Cart();
  run(c, "add A 3.33 3");
  assert.equal(run(c, "coupon 10"), "ok");
  assert.equal(c.total(), 999 - 99);
  run(c, "coupon 0");
  assert.equal(run(c, "total"), "$9.99");
  assert.ok(run(c, "coupon 101").startsWith("error:"));
  assert.throws(() => c.applyCoupon(2.5));
});
