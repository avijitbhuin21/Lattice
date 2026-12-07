import { Board } from "./board.ts";
import { formatDue } from "./dates.ts";

export function agenda(board: Board): string {
  const open = [...board.open()].sort((a, b) => a.due - b.due || a.id - b.id);
  return open.length ? open.map((t) => `${formatDue(t.due)} - ${t.title}`).join("\n") : "nothing to do";
}
