Rename `price::price_str` to `price::display_price`.

Rename the public function `price_str(cents: u64) -> String` to `display_price(cents: u64) -> String`
with identical behaviour, update every caller in the crate and its tests, and remove the old name
entirely.
