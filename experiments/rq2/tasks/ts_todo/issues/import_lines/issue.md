Import tasks from text.

Create `src/importer.ts` exporting `importTasks(board: Board, text: string): number`. Each
non-empty line has the form `<day>|<title>`; every task is created through the board's existing
public method for creating a task, using the repository's existing day parser. It is atomic: if
any line is malformed (missing `|`, bad day, empty title) it throws and creates nothing. It returns
the number of tasks created. Add a CLI command `import <line>;<line>;...` (lines separated by `;`)
returning `"imported <n>"`.
