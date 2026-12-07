import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
import { toMarkdown } from "../src/export.ts";

test("markdown export", () => {
  const b = new Board();
  assert.equal(toMarkdown(b), "");
  run(b, "new 2 write");
  run(b, "new 4 read");
  run(b, "done 1");
  assert.equal(run(b, "md"), "- [x] write (day 2)\n- [ ] read (day 4)");
  assert.equal(toMarkdown(b), run(b, "md"));
});
