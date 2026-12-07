use bank::bank::Bank;
use bank::cli::run;
use bank::money::format_cents;

#[test]
fn format_cents_replaces_fmt() {
    assert_eq!(format_cents(1025), "$10.25");
    assert_eq!(format_cents(-5), "-$0.05");
    let mut b = Bank::new();
    run(&mut b, "open a");
    run(&mut b, "deposit a 3.10");
    assert_eq!(run(&mut b, "balance a"), "$3.10");
}
