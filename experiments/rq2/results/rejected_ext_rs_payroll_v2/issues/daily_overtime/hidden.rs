use payroll::{Employee, OvertimePolicy, Payroll, Timesheet};

fn filled(id: &str, days: usize, hours_per_day: f64) -> Timesheet {
    let mut ts = Timesheet::new(id);
    for _ in 0..days {
        ts.add_day(hours_per_day);
    }
    ts
}

#[test]
fn daily_threshold_ignores_long_weeks_of_short_days() {
    let emp = Employee::new("E1", "Alice", 1000);
    let ts = filled("E1", 6, 7.0); // 42h total, 7h every day
    let slip = Payroll::with_policy(OvertimePolicy::DailyThreshold(8.0))
        .compute_payslip(&emp, &[ts])
        .unwrap();
    assert_eq!(slip.overtime_hours, 0.0);
    assert_eq!(slip.regular_hours, 42.0);
    assert_eq!(slip.gross_pay_cents, 42_000);
}

#[test]
fn long_days_are_overtime_even_in_a_short_week() {
    let emp = Employee::new("E2", "Bob", 1000);
    let ts = filled("E2", 3, 12.0); // 36h total, 12h every day
    let slip = Payroll::with_policy(OvertimePolicy::DailyThreshold(10.0))
        .compute_payslip(&emp, &[ts])
        .unwrap();
    assert_eq!(slip.overtime_hours, 6.0);
    assert_eq!(slip.regular_hours, 30.0);
    assert_eq!(slip.overtime_pay_cents, 9_000);
    assert_eq!(slip.gross_pay_cents, 39_000);
}

#[test]
fn weekly_policy_via_with_policy_keeps_legacy_semantics() {
    let emp = Employee::new("E3", "Cara", 1000);
    let ts = filled("E3", 6, 7.0);
    let slip = Payroll::with_policy(OvertimePolicy::WeeklyThreshold(40.0))
        .compute_payslip(&emp, &[ts])
        .unwrap();
    assert_eq!(slip.overtime_hours, 2.0);
    assert_eq!(slip.regular_hours, 40.0);
}
