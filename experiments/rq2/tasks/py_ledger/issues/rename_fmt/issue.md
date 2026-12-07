Rename `money.fmt` to `money.format_cents`.

`fmt` is too terse a name for a public helper. Rename it to `format_cents(cents: int) -> str`
with identical behaviour, update every caller in the repository, and remove the old name
entirely: `money` must no longer export `fmt`.
