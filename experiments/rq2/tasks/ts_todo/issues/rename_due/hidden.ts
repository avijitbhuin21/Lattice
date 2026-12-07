import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
import * as dates from "../src/dates.ts";

test("describeDay replaces formatDue", () => {
  assert.equal(dates.describeDay(7), "day 7");
  assert.equal("formatDue" in dates, false);
  const b = new Board();
  run(b, "new 4 x");
  assert.equal(run(b, "show 1"), "#1 x (day 4)");
});
