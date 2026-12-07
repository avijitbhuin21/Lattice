use stock::cli::run;
use stock::store::Store;
#[test]
fn discontinue() {
    let mut s = Store::new();
    run(&mut s, "add A 1.00 3");
    assert_eq!(run(&mut s, "drop A"), "dropped 3");
    assert_eq!(run(&mut s, "show A"), "error: unknown item A");
    assert_eq!(run(&mut s, "drop A"), "error: unknown item A");
}
