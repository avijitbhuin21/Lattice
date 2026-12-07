Seed a store from text.

Add a public module `seed` (`src/seed.rs`, declared in `lib.rs`) with
`pub fn seed(store: &mut Store, text: &str) -> Result<usize, String>`. Each non-empty line is
`<sku>,<price>,<qty>`; every item is added through the store's existing public method for adding
an item, prices parsed with the crate's existing price parser. It is atomic: any malformed line,
bad price or quantity, or a SKU that already exists (in the store or earlier in the text) returns
`Err` and adds nothing. Returns the number of items added. Add a CLI command
`seed <line>;<line>;...` returning `"seeded <n>"`.
