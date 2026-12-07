use stock::cli::run;
use stock::store::Store;
#[test]
fn valuation() {
    let mut s = Store::new();
    run(&mut s, "add A 1.20 5");
    run(&mut s, "add B 0.50 2");
    assert_eq!(stock::valuation::total_value(&s), 700);
    assert_eq!(run(&mut s, "value"), "value $7.00");
}
