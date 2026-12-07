import { test } from "node:test";
import assert from "node:assert/strict";
import { Board } from "../src/board.ts";
import { run } from "../src/cli.ts";
import { describeDay, parseDay } from "../src/dates.ts";

test("dates", () => {
  assert.equal(describeDay(3), "day 3");
  assert.equal(parseDay("12"), 12);
  assert.throws(() => parseDay("x"));
});

test("board", () => {
  const b = new Board();
  const t = b.create("write", 2);
  b.create("read", 5);
  b.complete(t.id);
  assert.deepEqual(b.open().map((x) => x.title), ["read"]);
  assert.throws(() => b.find(99));
  assert.throws(() => b.create(" ", 1));
});

test("cli", () => {
  const b = new Board();
  assert.equal(run(b, "new 4 buy milk"), "#1");
  assert.equal(run(b, "show 1"), "#1 buy milk (day 4)");
  assert.equal(run(b, "done 1"), "ok");
  assert.equal(run(b, "show 1"), "#1 buy milk (day 4) [done]");
  assert.ok(run(b, "show 9").startsWith("error:"));
});
