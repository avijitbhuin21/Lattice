use payroll::Employee;

#[test]
fn raise_is_applied_to_the_hourly_rate() {
    let mut emp = Employee::new("E1", "Alice", 2000);
    emp.apply_raise(5.0);
    assert_eq!(emp.hourly_rate_cents, 2100);
    assert_eq!(emp.id, "E1");
    assert_eq!(emp.name, "Alice");
}

#[test]
fn fractional_raise_results_round_to_the_nearest_cent() {
    let mut emp = Employee::new("E2", "Bob", 999);
    emp.apply_raise(3.5); // 999 * 1.035 = 1033.965 -> 1034
    assert_eq!(emp.hourly_rate_cents, 1034);
}
