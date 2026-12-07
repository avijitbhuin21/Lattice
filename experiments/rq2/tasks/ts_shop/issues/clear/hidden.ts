import { test } from "node:test";
import assert from "node:assert/strict";
import { Cart } from "../src/cart.ts";
import { run } from "../src/cli.ts";

test("clear", () => {
  const c = new Cart();
  run(c, "add A 1.00 2");
  run(c, "add B 1.00 1");
  assert.equal(run(c, "clear"), "cleared 2");
  assert.equal(c.total(), 0);
  assert.equal(c.clear(), 0);
});
