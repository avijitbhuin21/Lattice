use gradebook::{Gradebook, GradebookError};

#[test]
fn remove_student_removes_student_and_scores() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Alice");
    let aid = gb.add_assignment("HW1", 100.0);
    gb.record_score(sid, aid, 90.0).unwrap();
    assert!(gb.remove_student(sid).is_ok());
    assert!(gb.find_student(sid).is_none());
    assert_eq!(gb.get_score(sid, aid), None);
    assert_eq!(gb.students().len(), 0);
}

#[test]
fn remove_student_not_found() {
    let mut gb = Gradebook::new();
    let err = gb.remove_student(42).unwrap_err();
    assert_eq!(err, GradebookError::StudentNotFound(42));
}
