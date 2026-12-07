use bank::bank::{Bank, BankError};
use bank::cli::run;

#[test]
fn freeze_blocks_movement() {
    let mut b = Bank::new();
    for line in ["open a", "deposit a 5.00"] {
        run(&mut b, line);
    }
    assert_eq!(run(&mut b, "freeze a"), "ok");
    assert_eq!(run(&mut b, "deposit a 1.00"), "error: account a is frozen");
    assert_eq!(run(&mut b, "withdraw a 1.00"), "error: account a is frozen");
    assert_eq!(run(&mut b, "balance a"), "$5.00");
    assert_eq!(b.freeze("z"), Err(BankError::NoSuchAccount("z".into())));
}
