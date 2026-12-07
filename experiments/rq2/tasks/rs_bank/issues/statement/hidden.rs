use bank::bank::{Bank, BankError};
use bank::cli::run;
use bank::report::statement;

#[test]
fn statement_lists_history() {
    let mut b = Bank::new();
    for line in ["open a", "deposit a 5.00", "withdraw a 2.00", "open e"] {
        run(&mut b, line);
    }
    assert_eq!(statement(&b, "a").unwrap(), "deposit $5.00\nwithdraw $2.00\nbalance $3.00");
    assert_eq!(statement(&b, "e").unwrap(), "balance $0.00");
    assert_eq!(statement(&b, "z"), Err(BankError::NoSuchAccount("z".into())));
}
