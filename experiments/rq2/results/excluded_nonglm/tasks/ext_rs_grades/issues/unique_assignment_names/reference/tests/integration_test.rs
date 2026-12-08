use gradebook::{Gradebook, GradebookError};

#[test]
fn add_student_and_assignment() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Alice");
    let aid = gb.add_assignment("HW1", 100.0).unwrap();
    assert_eq!(gb.students().len(), 1);
    assert_eq!(gb.assignments().len(), 1);
    assert_eq!(sid, 1);
    assert_eq!(aid, 1);
}

#[test]
fn record_and_get_score() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Bob");
    let aid = gb.add_assignment("HW1", 100.0).unwrap();
    gb.record_score(sid, aid, 85.0).unwrap();
    assert_eq!(gb.get_score(sid, aid), Some(85.0));
}

#[test]
fn record_score_invalid_student() {
    let mut gb = Gradebook::new();
    let aid = gb.add_assignment("HW1", 100.0).unwrap();
    let err = gb.record_score(999, aid, 50.0).unwrap_err();
    assert_eq!(err, GradebookError::StudentNotFound(999));
}

#[test]
fn record_score_invalid_assignment() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Carol");
    let err = gb.record_score(sid, 999, 50.0).unwrap_err();
    assert_eq!(err, GradebookError::AssignmentNotFound(999));
}

#[test]
fn record_score_out_of_range() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Dave");
    let aid = gb.add_assignment("HW1", 100.0).unwrap();
    let result = gb.record_score(sid, aid, 150.0);
    assert!(result.is_err());
}

#[test]
fn average_for_student_with_no_scores() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Eve");
    assert_eq!(gb.average_for_student(sid), None);
}

#[test]
fn average_for_student_with_scores() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Frank");
    let a1 = gb.add_assignment("HW1", 100.0).unwrap();
    let a2 = gb.add_assignment("HW2", 50.0).unwrap();
    gb.record_score(sid, a1, 90.0).unwrap();
    gb.record_score(sid, a2, 40.0).unwrap();
    let avg = gb.average_for_student(sid).unwrap();
    assert!((avg - (130.0 / 150.0 * 100.0)).abs() < 1e-9);
}

#[test]
fn final_grade_letters() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Grace");
    let aid = gb.add_assignment("HW1", 100.0).unwrap();
    gb.record_score(sid, aid, 95.0).unwrap();
    assert_eq!(gb.final_grade(sid), Some('A'));
}

#[test]
fn class_average_for_assignment() {
    let mut gb = Gradebook::new();
    let s1 = gb.add_student("H1");
    let s2 = gb.add_student("H2");
    let aid = gb.add_assignment("HW1", 100.0).unwrap();
    gb.record_score(s1, aid, 80.0).unwrap();
    gb.record_score(s2, aid, 90.0).unwrap();
    assert_eq!(gb.class_average(aid), Some(85.0));
}
