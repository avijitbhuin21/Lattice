use bank::bank::Bank;
use bank::cli::run;
use bank::export::balances_csv;

#[test]
fn csv_export() {
    let mut b = Bank::new();
    assert_eq!(balances_csv(&b), "name,balance");
    for line in ["open b", "open a", "deposit a 3.00", "deposit b 0.05"] {
        run(&mut b, line);
    }
    assert_eq!(balances_csv(&b), "name,balance\na,$3.00\nb,$0.05");
    assert_eq!(run(&mut b, "export"), balances_csv(&b));
}
