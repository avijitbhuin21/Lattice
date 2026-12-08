use payroll::Timesheet;

#[test]
fn total_hours_sums_all_days() {
    let mut ts = Timesheet::new("E1");
    ts.add_day(7.5);
    ts.add_day(8.0);
    ts.add_day(0.5);
    assert_eq!(ts.total_hours(), 16.0);
}

#[test]
fn empty_timesheet_has_no_hours() {
    let ts = Timesheet::new("E2");
    assert!(ts.daily_hours.is_empty());
    assert_eq!(ts.total_hours(), 0.0);
}
