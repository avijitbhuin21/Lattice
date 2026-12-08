use payroll::{Employee, Payroll, Timesheet};

#[test]
fn payslip_text_matches_the_specified_format() {
    let emp = Employee::new("E1", "Alice", 2500);
    let mut ts = Timesheet::new("E1");
    for _ in 0..5 {
        ts.add_day(9.0);
    }
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    let expected = [
        "Payslip for Alice (E1)",
        "  regular hours: 40.00",
        "  overtime hours: 5.00",
        "  regular pay: $1000.00",
        "  overtime pay: $187.50",
        "  gross pay: $1187.50",
    ]
    .join("\n");
    assert_eq!(slip.to_text("Alice"), expected);
}

#[test]
fn payslip_text_without_overtime() {
    let emp = Employee::new("E7", "Dan", 1250);
    let mut ts = Timesheet::new("E7");
    ts.add_day(8.0);
    let slip = Payroll::new().compute_payslip(&emp, &[ts]).unwrap();
    let expected = [
        "Payslip for Dan (E7)",
        "  regular hours: 8.00",
        "  overtime hours: 0.00",
        "  regular pay: $100.00",
        "  overtime pay: $0.00",
        "  gross pay: $100.00",
    ]
    .join("\n");
    assert_eq!(slip.to_text("Dan"), expected);
}
