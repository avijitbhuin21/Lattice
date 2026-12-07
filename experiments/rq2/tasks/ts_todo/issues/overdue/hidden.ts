import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
test("overdue", () => {
  const b = new Board();
  run(b, "new 5 a");
  run(b, "new 1 b");
  run(b, "new 3 c");
  run(b, "done 2");
  assert.equal(run(b, "overdue 6"), "#3 #1");
  assert.equal(run(b, "overdue 0"), "none");
  assert.ok(run(b, "overdue x").startsWith("error:"));
});
