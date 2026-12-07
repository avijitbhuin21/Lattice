use bank::bank::{Bank, BankError};
use bank::cli::run;
use bank::money::{format_cents, parse_amount};

#[test]
fn money() {
    assert_eq!(parse_amount("12.5"), Ok(1250));
    assert_eq!(parse_amount("3"), Ok(300));
    assert!(parse_amount("1.234").is_err());
    assert!(parse_amount("-1").is_err());
    assert_eq!(format_cents(1205), "$12.05");
    assert_eq!(format_cents(-5), "-$0.05");
}

#[test]
fn bank_basics() {
    let mut b = Bank::new();
    b.open("a").unwrap();
    b.deposit("a", 500).unwrap();
    b.withdraw("a", 200).unwrap();
    assert_eq!(b.balance("a"), Ok(300));
    assert_eq!(b.withdraw("a", 301), Err(BankError::InsufficientFunds));
    assert_eq!(b.open("a"), Err(BankError::AccountExists("a".into())));
}

#[test]
fn cli() {
    let mut b = Bank::new();
    assert_eq!(run(&mut b, "open a"), "ok");
    assert_eq!(run(&mut b, "deposit a 12.50"), "ok");
    assert_eq!(run(&mut b, "withdraw a 2.25"), "ok");
    assert_eq!(run(&mut b, "balance a"), "$10.25");
    assert!(run(&mut b, "withdraw a 99.00").starts_with("error:"));
    assert!(run(&mut b, "frob").starts_with("error:"));
}
