use stock::cli::run;
use stock::store::Store;
#[test]
fn display_price_replaces_price_str() {
    assert_eq!(stock::price::display_price(1205), "$12.05");
    let mut s = Store::new();
    run(&mut s, "add A 1.20 5");
    assert_eq!(run(&mut s, "show A"), "A x5 @ $1.20");
}
