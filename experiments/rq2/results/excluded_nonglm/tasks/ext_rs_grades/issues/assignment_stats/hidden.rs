use gradebook::Gradebook;

#[test]
fn assignment_stats_computed() {
    let mut gb = Gradebook::new();
    let s1 = gb.add_student("A");
    let s2 = gb.add_student("B");
    let s3 = gb.add_student("C");
    let aid = gb.add_assignment("HW1", 100.0);
    gb.record_score(s1, aid, 60.0).unwrap();
    gb.record_score(s2, aid, 90.0).unwrap();
    gb.record_score(s3, aid, 75.0).unwrap();
    let (min, max, avg) = gb.assignment_stats(aid).unwrap();
    assert_eq!(min, 60.0);
    assert_eq!(max, 90.0);
    assert!((avg - 75.0).abs() < 1e-9);
}

#[test]
fn assignment_stats_none_for_unknown_assignment() {
    let gb = Gradebook::new();
    assert_eq!(gb.assignment_stats(123), None);
}
