use stock::cli::run;
use stock::store::Store;
#[test]
fn insert_replaces_add_item() {
    let mut s = Store::new();
    s.insert("A", 120, 5).unwrap();
    assert!(s.insert("A", 1, 1).is_err());
    assert_eq!(run(&mut s, "add B 1.00 1"), "ok");
    assert_eq!(s.skus(), vec!["A".to_string(), "B".to_string()]);
}
