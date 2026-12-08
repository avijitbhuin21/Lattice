use payroll::{Employee, Payroll, PayrollError, Timesheet};

#[test]
fn straight_time_pay() {
    let emp = Employee::new("E1", "Alice", 2500);
    let mut ts = Timesheet::new("E1");
    for _ in 0..5 {
        ts.add_day(8.0);
    } // 40 hours
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    assert_eq!(slip.regular_hours, 40.0);
    assert_eq!(slip.overtime_hours, 0.0);
    assert_eq!(slip.regular_pay_cents, 100_000);
    assert_eq!(slip.overtime_pay_cents, 0);
    assert_eq!(slip.gross_pay_cents, 100_000);
}

#[test]
fn overtime_is_paid_at_time_and_a_half() {
    let emp = Employee::new("E2", "Bob", 2500);
    let mut ts = Timesheet::new("E2");
    for _ in 0..5 {
        ts.add_day(9.0);
    } // 45 hours
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    assert_eq!(slip.overtime_hours, 5.0);
    assert_eq!(slip.regular_pay_cents, 100_000);
    assert_eq!(slip.overtime_pay_cents, 18_750);
    assert_eq!(slip.gross_pay_cents, 118_750);
}

#[test]
fn custom_overtime_settings() {
    let emp = Employee::new("E3", "Cara", 1000);
    let mut ts = Timesheet::new("E3");
    for _ in 0..4 {
        ts.add_day(9.0);
    } // 36 hours
    let slip = Payroll::with_overtime(30.0, 2.0)
        .compute_payslip(&emp, &[ts])
        .unwrap();
    assert_eq!(slip.overtime_hours, 6.0);
    assert_eq!(slip.overtime_pay_cents, 12_000);
    assert_eq!(slip.gross_pay_cents, 42_000);
}

#[test]
fn multiple_timesheets_are_summed() {
    let emp = Employee::new("E4", "Dan", 1000);
    let mut a = Timesheet::new("E4");
    a.add_day(4.0);
    let mut b = Timesheet::new("E4");
    b.add_day(2.0);
    b.add_day(1.5);
    let slip = Payroll::new().compute_payslip(&emp, &[a, b]).unwrap();
    assert_eq!(slip.regular_hours, 7.5);
    assert_eq!(slip.regular_pay_cents, 7_500);
}

#[test]
fn mismatched_timesheet_is_rejected() {
    let emp = Employee::new("E1", "Alice", 2500);
    let ts = Timesheet::new("E9");
    let err = Payroll::new().compute_payslip(&emp, &[ts]).unwrap_err();
    match err {
        PayrollError::EmployeeMismatch {
            timesheet_id,
            employee_id,
        } => {
            assert_eq!(timesheet_id, "E9");
            assert_eq!(employee_id, "E1");
        }
        other => panic!("unexpected error: {:?}", other),
    }
}
