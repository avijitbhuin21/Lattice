Add event search by name.

In src/ticketing.ts add:

`findEventsByName(query: string): Event[]`

- Performs a case-insensitive substring match of `query` against each event's `name`.
- Returns the matching events sorted ascending by `name` (using `String.prototype.localeCompare`).
- Returns an empty array if nothing matches.
