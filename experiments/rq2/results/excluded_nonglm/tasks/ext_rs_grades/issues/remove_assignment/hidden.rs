use gradebook::{Gradebook, GradebookError};

#[test]
fn remove_assignment_removes_scores() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Alice");
    let aid = gb.add_assignment("HW1", 100.0);
    gb.record_score(sid, aid, 80.0).unwrap();
    assert!(gb.remove_assignment(aid).is_ok());
    assert_eq!(gb.assignments().len(), 0);
    assert_eq!(gb.get_score(sid, aid), None);
}

#[test]
fn remove_assignment_not_found() {
    let mut gb = Gradebook::new();
    let err = gb.remove_assignment(55).unwrap_err();
    assert_eq!(err, GradebookError::AssignmentNotFound(55));
}
