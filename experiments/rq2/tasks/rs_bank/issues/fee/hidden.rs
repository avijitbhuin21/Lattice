use bank::bank::{Bank, ATM_FEE};
use bank::cli::run;

#[test]
fn atm_fee() {
    assert_eq!(ATM_FEE, 25);
    let mut b = Bank::new();
    for line in ["open a", "deposit a 5.00"] {
        run(&mut b, line);
    }
    assert_eq!(run(&mut b, "atm a 2.00"), "ok");
    assert_eq!(run(&mut b, "balance a"), "$2.75");
    let h = b.history("a").unwrap();
    assert_eq!(h[h.len() - 2..], [("withdraw".to_string(), 200), ("fee".to_string(), 25)]);
    assert!(run(&mut b, "atm a 2.75").starts_with("error:"));
    assert_eq!(run(&mut b, "balance a"), "$2.75");
    assert_eq!(run(&mut b, "withdraw a 1.00"), "ok");
    assert_eq!(run(&mut b, "balance a"), "$1.75");
}
