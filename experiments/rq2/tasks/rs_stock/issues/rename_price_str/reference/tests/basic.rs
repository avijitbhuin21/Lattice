use stock::cli::run;
use stock::price::{parse_price, display_price};
use stock::store::{StockError, Store};

#[test]
fn price() {
    assert_eq!(parse_price("1.5"), Ok(150));
    assert!(parse_price("x").is_err());
    assert_eq!(display_price(1205), "$12.05");
}

#[test]
fn store() {
    let mut s = Store::new();
    s.add_item("A", 120, 5).unwrap();
    assert_eq!(s.add_item("A", 1, 1), Err(StockError::Duplicate("A".into())));
    assert_eq!(s.sell("A", 2), Ok(240));
    assert_eq!(s.sell("A", 9), Err(StockError::OutOfStock("A".into())));
    assert_eq!(s.item("A").unwrap().qty, 3);
}

#[test]
fn cli() {
    let mut s = Store::new();
    assert_eq!(run(&mut s, "add A 1.20 5"), "ok");
    assert_eq!(run(&mut s, "sell A 2"), "$2.40");
    assert_eq!(run(&mut s, "show A"), "A x3 @ $1.20");
    assert!(run(&mut s, "sell Z 1").starts_with("error:"));
}
