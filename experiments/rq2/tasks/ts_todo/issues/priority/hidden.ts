import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
test("priority", () => {
  const b = new Board();
  run(b, "new 4 x");
  assert.equal(run(b, "show 1"), "#1 x (day 4)");
  assert.equal(run(b, "prio 1 high"), "ok");
  assert.equal(run(b, "show 1"), "#1 x (day 4) !high");
  assert.equal(run(b, "prio 1 urgent"), "error: bad priority");
});
