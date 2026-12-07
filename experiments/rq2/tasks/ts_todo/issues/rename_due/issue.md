Rename `formatDue` to `describeDay`.

In `src/dates.ts`, rename the exported function `formatDue` to `describeDay` with identical
behaviour, update every caller in the repository (including tests), and remove the old export
entirely: `dates.ts` must no longer export `formatDue`.
