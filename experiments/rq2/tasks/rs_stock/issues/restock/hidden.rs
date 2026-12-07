use stock::cli::run;
use stock::store::Store;
#[test]
fn restock() {
    let mut s = Store::new();
    run(&mut s, "add A 1.00 1");
    assert_eq!(run(&mut s, "restock A 4"), "ok");
    assert_eq!(run(&mut s, "show A"), "A x5 @ $1.00");
    assert_eq!(run(&mut s, "restock A 0"), "error: invalid quantity");
    assert_eq!(run(&mut s, "restock Z 1"), "error: unknown item Z");
}
