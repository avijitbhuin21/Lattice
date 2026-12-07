List overdue tasks.

Add `Board.overdue(today: number): Task[]` returning open tasks whose due day is strictly before
`today`, sorted by due day then id. Add a CLI command `overdue <today>` returning the ids as
`"#1 #3"` (space separated, in that order), or `"none"`. `today` is parsed with the repository's
existing day parser.
