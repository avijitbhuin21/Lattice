import { Board } from "./board.ts";
import { formatDue } from "./dates.ts";

export function toMarkdown(board: Board): string {
  return board.tasks.map((t) => `- [${t.done ? "x" : " "}] ${t.title} (${formatDue(t.due)})`).join("\n");
}
