import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
test("agenda", () => {
  const b = new Board();
  assert.equal(run(b, "agenda"), "nothing to do");
  run(b, "new 5 read");
  run(b, "new 2 write");
  run(b, "new 2 call");
  run(b, "done 3");
  assert.equal(run(b, "agenda"), "day 2 - write\nday 5 - read");
});
