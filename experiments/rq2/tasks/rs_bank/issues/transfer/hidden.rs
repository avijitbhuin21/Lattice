use bank::bank::{Bank, BankError};
use bank::cli::run;
use bank::transfers::transfer;

#[test]
fn transfers() {
    let mut b = Bank::new();
    for line in ["open a", "open b", "deposit a 10.00"] {
        run(&mut b, line);
    }
    transfer(&mut b, "a", "b", 250).unwrap();
    assert_eq!((b.balance("a"), b.balance("b")), (Ok(750), Ok(250)));
    assert_eq!(transfer(&mut b, "a", "a", 1), Err(BankError::InvalidAmount));
    assert_eq!(transfer(&mut b, "b", "a", 10_000), Err(BankError::InsufficientFunds));
    assert_eq!(transfer(&mut b, "a", "z", 1), Err(BankError::NoSuchAccount("z".into())));
    assert_eq!(b.balance("a"), Ok(750));
    assert_eq!(run(&mut b, "transfer a b 1.50"), "ok");
    assert_eq!(run(&mut b, "balance b"), "$4.00");
}
