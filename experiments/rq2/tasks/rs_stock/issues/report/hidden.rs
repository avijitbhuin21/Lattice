use stock::cli::run;
use stock::store::Store;
#[test]
fn stock_report() {
    let mut s = Store::new();
    assert_eq!(stock::report::stock_report(&s), "");
    run(&mut s, "add B 0.50 2");
    run(&mut s, "add A 1.20 5");
    assert_eq!(run(&mut s, "report"), "A x5 @ $1.20\nB x2 @ $0.50");
}
