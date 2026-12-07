use stock::cli::run;
use stock::store::Store;
#[test]
fn seed_is_atomic() {
    let mut s = Store::new();
    assert_eq!(stock::seed::seed(&mut s, "A,1.00,2\n\nB,0.50,1"), Ok(2));
    assert!(stock::seed::seed(&mut s, "C,1.00,1\nA,1.00,1").is_err());
    assert_eq!(s.skus().len(), 2);
    assert_eq!(run(&mut s, "seed D,2.00,3;E,0.10,1"), "seeded 2");
    assert_eq!(run(&mut s, "show D"), "D x3 @ $2.00");
    assert!(run(&mut s, "seed F,x,1").starts_with("error:"));
    assert_eq!(s.skus().len(), 4);
}
