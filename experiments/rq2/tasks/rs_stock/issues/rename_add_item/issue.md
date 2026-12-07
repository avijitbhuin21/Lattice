Rename `Store::add_item` to `Store::insert`.

Rename the method with identical signature, errors and behaviour, update every caller in the crate
and its tests (the CLI command stays `add`), and remove the old name entirely.
