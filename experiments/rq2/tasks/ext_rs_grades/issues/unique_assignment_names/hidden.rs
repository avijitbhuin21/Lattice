use gradebook::{Gradebook, GradebookError};

#[test]
fn duplicate_assignment_name_rejected() {
    let mut gb = Gradebook::new();
    let first = gb.add_assignment("HW1", 100.0).unwrap();
    assert_eq!(first, 1);
    let err = gb.add_assignment("HW1", 50.0).unwrap_err();
    assert_eq!(err, GradebookError::DuplicateAssignment("HW1".to_string()));
    assert_eq!(gb.assignments().len(), 1);
}

#[test]
fn distinct_assignment_names_allowed() {
    let mut gb = Gradebook::new();
    let a1 = gb.add_assignment("HW1", 100.0).unwrap();
    let a2 = gb.add_assignment("HW2", 100.0).unwrap();
    assert_ne!(a1, a2);
    assert_eq!(gb.assignments().len(), 2);
}
