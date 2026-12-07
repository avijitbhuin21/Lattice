Allow deleting tasks.

Add `Board.remove(id: number): void`, which deletes the task (unknown id throws the same error as
`find`). Ids are never reused. Add a CLI command `rm <id>` returning `"ok"`.
