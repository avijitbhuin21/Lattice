use bank::bank::{Bank, BankError};
use bank::cli::run;

#[test]
fn credit_and_debit() {
    let mut b = Bank::new();
    b.open("a").unwrap();
    b.credit("a", 500).unwrap();
    b.debit("a", 120).unwrap();
    assert_eq!(b.balance("a"), Ok(380));
    assert_eq!(b.history("a").unwrap(), vec![("deposit".to_string(), 500), ("withdraw".to_string(), 120)]);
    assert_eq!(b.debit("a", 1000), Err(BankError::InsufficientFunds));
    assert_eq!(run(&mut b, "deposit a 1.00"), "ok");
    assert_eq!(run(&mut b, "withdraw a 0.80"), "ok");
    assert_eq!(b.balance("a"), Ok(400));
}
