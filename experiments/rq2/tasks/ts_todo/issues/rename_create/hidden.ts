import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
test("add replaces create", () => {
  const b = new Board();
  const t = b.add("write", 3);
  assert.equal(t.id, 1);
  assert.throws(() => b.add(" ", 1));
  assert.equal("create" in b, false);
  assert.equal(run(b, "new 4 read"), "#2");
});
