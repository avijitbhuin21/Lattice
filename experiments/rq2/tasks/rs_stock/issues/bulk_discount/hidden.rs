use stock::cli::run;
use stock::store::Store;
#[test]
fn bulk_discount() {
    let mut s = Store::new();
    run(&mut s, "add A 1.00 30");
    assert_eq!(run(&mut s, "sell A 9"), "$9.00");
    assert_eq!(run(&mut s, "sell A 10"), "$9.00");
    assert_eq!(run(&mut s, "sell A 11"), "$9.90");
}
