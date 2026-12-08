use payroll::{Employee, Payroll, PayrollError, Timesheet};

#[test]
fn negative_hours_are_rejected() {
    let emp = Employee::new("E1", "Alice", 2500);
    let mut ts = Timesheet::new("E1");
    ts.add_day(8.0);
    ts.add_day(-2.0);
    let result = Payroll::new().compute_payslip(&emp, &[ts]);
    assert_eq!(result, Err(PayrollError::NegativeHours));
}

#[test]
fn negative_hours_in_any_timesheet_are_rejected() {
    let emp = Employee::new("E2", "Bob", 2500);
    let mut a = Timesheet::new("E2");
    a.add_day(8.0);
    let mut b = Timesheet::new("E2");
    b.add_day(-0.5);
    let result = Payroll::new().compute_payslip(&emp, &[a, b]);
    assert_eq!(result, Err(PayrollError::NegativeHours));
}

#[test]
fn zero_hours_are_allowed() {
    let emp = Employee::new("E1", "Alice", 2500);
    let mut ts = Timesheet::new("E1");
    ts.add_day(0.0);
    ts.add_day(8.0);
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    assert_eq!(slip.regular_hours, 8.0);
    assert_eq!(slip.gross_pay_cents, 20_000);
}
