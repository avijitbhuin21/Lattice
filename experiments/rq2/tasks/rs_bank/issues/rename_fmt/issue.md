Rename `money::fmt` to `money::format_cents`.

Rename the public function `fmt(cents: i64) -> String` in `src/money.rs` to
`format_cents(cents: i64) -> String` with identical behaviour, update every caller in the crate
and its tests, and remove the old name entirely.
