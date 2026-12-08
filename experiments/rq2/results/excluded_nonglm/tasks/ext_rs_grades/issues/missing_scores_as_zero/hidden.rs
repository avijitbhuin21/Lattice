use gradebook::Gradebook;

#[test]
fn missing_scores_count_as_zero() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Alice");
    let a1 = gb.add_assignment("HW1", 100.0);
    let a2 = gb.add_assignment("HW2", 100.0);
    gb.record_score(sid, a1, 50.0).unwrap();
    let avg = gb.average_for_student(sid).unwrap();
    assert!((avg - 25.0).abs() < 1e-9);
}

#[test]
fn average_none_when_no_assignments_exist() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Bob");
    assert_eq!(gb.average_for_student(sid), None);
}
