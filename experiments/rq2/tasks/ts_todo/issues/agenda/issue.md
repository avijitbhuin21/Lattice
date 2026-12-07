Add an agenda view.

Create `src/agenda.ts` exporting `agenda(board: Board): string`: one line per *open* task sorted
by due day then id, formatted `"<due> - <title>"` where `<due>` uses the repository's existing
due-day formatter (for example `day 4 - buy milk`). Lines are joined with `\n`; with no open
tasks it returns `"nothing to do"`. Add a CLI command `agenda` returning the same text.
