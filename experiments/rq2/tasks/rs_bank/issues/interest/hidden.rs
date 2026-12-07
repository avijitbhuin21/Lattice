use bank::bank::{Bank, BankError};
use bank::cli::run;
use bank::interest::apply_interest;

#[test]
fn interest_paid() {
    let mut b = Bank::new();
    for line in ["open a", "open b", "open c", "deposit a 100.00", "deposit b 0.10"] {
        run(&mut b, line);
    }
    assert_eq!(apply_interest(&mut b, 150).unwrap(), vec![("a".to_string(), 150)]);
    assert_eq!(run(&mut b, "balance a"), "$101.50");
    assert_eq!(run(&mut b, "balance b"), "$0.10");
    assert_eq!(apply_interest(&mut b, -1), Err(BankError::InvalidAmount));
}
