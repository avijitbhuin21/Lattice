import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
import { importTasks } from "../src/importer.ts";

test("importTasks is atomic", () => {
  const b = new Board();
  assert.equal(importTasks(b, "3|write\n\n1|read"), 2);
  assert.throws(() => importTasks(b, "2|ok\nx|bad"));
  assert.equal(b.tasks.length, 2);
  assert.equal(run(b, "import 4|call mom;5|walk"), "imported 2");
  assert.equal(run(b, "show 3"), "#3 call mom (day 4)");
  assert.ok(run(b, "import 1|").startsWith("error:"));
  assert.equal(b.tasks.length, 4);
});
