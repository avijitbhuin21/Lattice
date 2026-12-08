use payroll::{Employee, Payroll, Timesheet};

#[test]
fn no_tax_rate_means_zero_tax() {
    let emp = Employee::new("E1", "Alice", 2500);
    let mut ts = Timesheet::new("E1");
    ts.add_day(40.0);
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    assert_eq!(slip.tax_cents, 0);
    assert_eq!(slip.net_pay_cents, slip.gross_pay_cents);
    assert_eq!(slip.net_pay_cents, 100_000);
}

#[test]
fn flat_tax_is_withheld_from_gross_pay() {
    let emp = Employee::new("E2", "Bob", 2500);
    let mut ts = Timesheet::new("E2");
    for _ in 0..5 {
        ts.add_day(9.0);
    }
    let slip = Payroll::with_tax_rate(0.2)
        .compute_payslip(&emp, &[ts])
        .unwrap();
    assert_eq!(slip.gross_pay_cents, 118_750);
    assert_eq!(slip.tax_cents, 23_750);
    assert_eq!(slip.net_pay_cents, 95_000);
}

#[test]
fn fifteen_percent_tax() {
    let emp = Employee::new("E3", "Cara", 1000);
    let mut ts = Timesheet::new("E3");
    ts.add_day(40.0);
    let slip = Payroll::with_tax_rate(0.15)
        .compute_payslip(&emp, &[ts])
        .unwrap();
    assert_eq!(slip.gross_pay_cents, 40_000);
    assert_eq!(slip.tax_cents, 6_000);
    assert_eq!(slip.net_pay_cents, 34_000);
}
