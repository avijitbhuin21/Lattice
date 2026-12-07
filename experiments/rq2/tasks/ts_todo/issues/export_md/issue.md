Export the board as Markdown.

Create `src/export.ts` exporting `toMarkdown(board: Board): string`: one line per task in id order,
`"- [ ] <title> (<due>)"` for open tasks and `"- [x] <title> (<due>)"` for done ones, where `<due>`
uses the repository's existing due-day formatter. Lines are joined with `\n`; an empty board gives
`""`. Add a CLI command `md` returning the same text.
