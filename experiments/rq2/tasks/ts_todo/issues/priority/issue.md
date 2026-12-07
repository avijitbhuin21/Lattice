Add task priorities.

Tasks get a `priority: "low" | "normal" | "high"` field, `"normal"` by default. Add
`Board.setPriority(id: number, priority: string): void` that throws `Error("bad priority")` for
any other value. `show` appends ` !high` / ` !low` after the due part for non-normal priorities
(for example `#1 x (day 4) !high`). Add a CLI command `prio <id> <priority>` returning `"ok"`.
