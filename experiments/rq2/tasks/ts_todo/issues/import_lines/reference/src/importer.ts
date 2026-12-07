import { Board } from "./board.ts";
import { parseDay } from "./dates.ts";

export function importTasks(board: Board, text: string): number {
  const rows = text.split("\n").filter((l) => l.trim() !== "").map((l) => {
    const i = l.indexOf("|");
    if (i < 0) throw new Error(`bad line ${l}`);
    const title = l.slice(i + 1);
    if (title.trim() === "") throw new Error("title required");
    return { due: parseDay(l.slice(0, i)), title };
  });
  for (const r of rows) board.create(r.title, r.due);
  return rows.length;
}
