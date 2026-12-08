use gradebook::{Gradebook, GradebookError};

#[test]
fn rename_student_updates_name() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Alice");
    gb.rename_student(sid, "Alicia").unwrap();
    assert_eq!(gb.find_student(sid).unwrap().name, "Alicia");
}

#[test]
fn rename_student_not_found() {
    let mut gb = Gradebook::new();
    let err = gb.rename_student(999, "X").unwrap_err();
    assert_eq!(err, GradebookError::StudentNotFound(999));
}
