import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
test("remove", () => {
  const b = new Board();
  run(b, "new 1 a");
  run(b, "new 2 b");
  assert.equal(run(b, "rm 1"), "ok");
  assert.ok(run(b, "show 1").startsWith("error:"));
  assert.ok(run(b, "rm 1").startsWith("error:"));
  assert.equal(run(b, "new 3 c"), "#3");
});
