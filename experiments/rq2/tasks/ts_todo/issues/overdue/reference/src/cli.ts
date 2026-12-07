import { Board } from "./board.ts";
import { formatDue, parseDay } from "./dates.ts";

export function run(board: Board, line: string): string {
  const [cmd, ...args] = line.trim().split(/\s+/);
  try {
    if (cmd === "new" && args.length >= 2) {
      const t = board.create(args.slice(1).join(" "), parseDay(args[0]));
      return `#${t.id}`;
    }
    if (cmd === "done" && args.length === 1) {
      board.complete(Number(args[0]));
      return "ok";
    }
    if (cmd === "overdue" && args.length === 1) {
      const late = board.overdue(parseDay(args[0]));
      return late.length ? late.map((t) => `#${t.id}`).join(" ") : "none";
    }
    if (cmd === "show" && args.length === 1) {
      const t = board.find(Number(args[0]));
      return `#${t.id} ${t.title} (${formatDue(t.due)})${t.done ? " [done]" : ""}`;
    }
  } catch (e) {
    return `error: ${(e as Error).message}`;
  }
  return `error: unknown command ${line}`;
}
