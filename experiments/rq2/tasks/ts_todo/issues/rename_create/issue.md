Rename `Board.create` to `Board.add`.

Rename the method `create(title, due)` on `Board` to `add(title, due)` with identical behaviour
and errors, update every caller in the repository (including tests), and remove the old name
entirely: `Board` instances must no longer have a `create` method. The CLI command stays `new`.
