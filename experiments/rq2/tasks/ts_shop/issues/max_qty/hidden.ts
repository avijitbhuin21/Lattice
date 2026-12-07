import { test } from "node:test";
import assert from "node:assert/strict";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";

test("qty cap", () => {
  const c = new Cart();
  assert.equal(run(c, "add A 1.00 98"), "ok");
  assert.equal(run(c, "add A 1.00 1"), "ok");
  assert.equal(run(c, "add A 1.00 1"), "error: qty limit exceeded");
  assert.equal(run(c, "total"), "$99.00");
  assert.equal(run(c, "add B 1.00 100"), "error: qty limit exceeded");
});
