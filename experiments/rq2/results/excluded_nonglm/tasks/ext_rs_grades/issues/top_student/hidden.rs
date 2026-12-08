use gradebook::Gradebook;

#[test]
fn top_student_returns_highest_average() {
    let mut gb = Gradebook::new();
    let s1 = gb.add_student("Alice");
    let s2 = gb.add_student("Bob");
    let aid = gb.add_assignment("HW1", 100.0);
    gb.record_score(s1, aid, 70.0).unwrap();
    gb.record_score(s2, aid, 95.0).unwrap();
    let top = gb.top_student().unwrap();
    assert_eq!(top.name, "Bob");
}

#[test]
fn top_student_none_when_no_scores() {
    let mut gb = Gradebook::new();
    gb.add_student("Alice");
    assert!(gb.top_student().is_none());
}
