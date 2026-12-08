use gradebook::Gradebook;

#[test]
fn csv_export_format() {
    let mut gb = Gradebook::new();
    let sid = gb.add_student("Alice");
    let aid = gb.add_assignment("HW1", 100.0);
    gb.record_score(sid, aid, 90.0).unwrap();
    let csv = gb.to_csv();
    let expected = "Name,HW1,Average,Grade\nAlice,90.0,90.00,A\n";
    assert_eq!(csv, expected);
}
