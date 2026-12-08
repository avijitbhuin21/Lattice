use payroll::{Employee, Payroll, Timesheet};

#[test]
fn regular_pay_rounds_half_up_to_the_nearest_cent() {
    let emp = Employee::new("E1", "Alice", 999);
    let mut ts = Timesheet::new("E1");
    ts.add_day(2.5); // 2.5h * 999c = 2497.5c
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    assert_eq!(slip.regular_pay_cents, 2498);
    assert_eq!(slip.gross_pay_cents, 2498);
}

#[test]
fn overtime_pay_rounds_half_up_to_the_nearest_cent() {
    let emp = Employee::new("E2", "Bob", 1001);
    let mut ts = Timesheet::new("E2");
    ts.add_day(41.0); // 40h regular + 1h overtime
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    assert_eq!(slip.regular_pay_cents, 40_040);
    assert_eq!(slip.overtime_pay_cents, 1502); // 1501.5c rounds to 1502c
    assert_eq!(slip.gross_pay_cents, 41_542);
}
