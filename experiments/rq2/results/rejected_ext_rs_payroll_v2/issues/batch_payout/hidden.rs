use payroll::{Employee, Payroll, PayrollError, Timesheet};

#[test]
fn batch_run_produces_one_payslip_per_employee_in_order() {
    let alice = Employee::new("E1", "Alice", 2500);
    let bob = Employee::new("E2", "Bob", 1000);
    let mut ta = Timesheet::new("E1");
    ta.add_day(40.0);
    let mut tb1 = Timesheet::new("E2");
    tb1.add_day(4.0);
    let mut tb2 = Timesheet::new("E2");
    tb2.add_day(2.0);
    let slips = Payroll::new()
        .compute_for_employees(&[alice, bob], &[tb1, ta, tb2])
        .unwrap();
    assert_eq!(slips.len(), 2);
    assert_eq!(slips[0].employee_id, "E1");
    assert_eq!(slips[0].gross_pay_cents, 100_000);
    assert_eq!(slips[1].employee_id, "E2");
    assert_eq!(slips[1].regular_hours, 6.0);
    assert_eq!(slips[1].gross_pay_cents, 6_000);
}

#[test]
fn batch_run_fails_when_an_employee_has_no_timesheet() {
    let alice = Employee::new("E1", "Alice", 2500);
    let bob = Employee::new("E2", "Bob", 1000);
    let mut ta = Timesheet::new("E1");
    ta.add_day(40.0);
    let result = Payroll::new().compute_for_employees(&[alice, bob], &[ta]);
    match result {
        Err(PayrollError::MissingTimesheet { employee_id }) => {
            assert_eq!(employee_id, "E2");
        }
        other => panic!("expected MissingTimesheet, got {:?}", other),
    }
}

#[test]
fn timesheets_matching_no_employee_are_ignored() {
    let alice = Employee::new("E1", "Alice", 2500);
    let mut ta = Timesheet::new("E1");
    ta.add_day(40.0);
    let orphan = Timesheet::new("E9");
    let slips = Payroll::new()
        .compute_for_employees(&[alice], &[orphan, ta])
        .unwrap();
    assert_eq!(slips.len(), 1);
    assert_eq!(slips[0].gross_pay_cents, 100_000);
}
