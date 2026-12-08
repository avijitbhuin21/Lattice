use payroll::{Timesheet, TimesheetEntry};

#[test]
fn dated_entries_are_recorded_in_order() {
    let mut ts = Timesheet::new("E1");
    ts.add_dated_day("2024-06-03", 8.0);
    ts.add_dated_day("2024-06-04", 7.5);
    ts.add_dated_day("2024-06-05", 0.5);
    let entries = ts.dated_entries();
    assert_eq!(
        entries,
        vec![
            TimesheetEntry {
                date: "2024-06-03".to_string(),
                hours: 8.0
            },
            TimesheetEntry {
                date: "2024-06-04".to_string(),
                hours: 7.5
            },
            TimesheetEntry {
                date: "2024-06-05".to_string(),
                hours: 0.5
            },
        ]
    );
    assert_eq!(ts.total_hours(), 16.0);
}

#[test]
fn plain_days_do_not_appear_as_dated_entries() {
    let mut ts = Timesheet::new("E2");
    ts.add_day(8.0);
    ts.add_dated_day("2024-06-03", 4.0);
    assert_eq!(ts.dated_entries().len(), 1);
    assert_eq!(ts.daily_hours, vec![8.0, 4.0]);
}
