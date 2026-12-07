use crate::assignment::Assignment;
use crate::student::Student;
use std::collections::HashMap;

#[derive(Debug, PartialEq, Clone)]
pub enum GradebookError {
    StudentNotFound(u32),
    AssignmentNotFound(u32),
    InvalidScore(String),
}

impl std::fmt::Display for GradebookError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GradebookError::StudentNotFound(id) => write!(f, "student {} not found", id),
            GradebookError::AssignmentNotFound(id) => write!(f, "assignment {} not found", id),
            GradebookError::InvalidScore(msg) => write!(f, "invalid score: {}", msg),
        }
    }
}

impl std::error::Error for GradebookError {}

#[derive(Debug, Default)]
pub struct Gradebook {
    students: Vec<Student>,
    assignments: Vec<Assignment>,
    scores: HashMap<(u32, u32), f64>,
    next_student_id: u32,
    next_assignment_id: u32,
}

impl Gradebook {
    pub fn new() -> Self {
        Gradebook {
            students: Vec::new(),
            assignments: Vec::new(),
            scores: HashMap::new(),
            next_student_id: 1,
            next_assignment_id: 1,
        }
    }

    pub fn add_student(&mut self, name: &str) -> u32 {
        let id = self.next_student_id;
        self.next_student_id += 1;
        self.students.push(Student::new(id, name));
        id
    }

    pub fn add_assignment(&mut self, name: &str, max_points: f64) -> u32 {
        let id = self.next_assignment_id;
        self.next_assignment_id += 1;
        self.assignments.push(Assignment::new(id, name, max_points));
        id
    }

    pub fn students(&self) -> &[Student] {
        &self.students
    }

    pub fn assignments(&self) -> &[Assignment] {
        &self.assignments
    }

    pub fn find_student(&self, id: u32) -> Option<&Student> {
        self.students.iter().find(|s| s.id == id)
    }

    pub fn find_assignment(&self, id: u32) -> Option<&Assignment> {
        self.assignments.iter().find(|a| a.id == id)
    }

    pub fn to_csv(&self) -> String {
        let mut out = String::new();
        out.push_str("Name");
        for a in &self.assignments {
            out.push(',');
            out.push_str(&a.name);
        }
        out.push_str(",Average,Grade\n");
        for s in &self.students {
            out.push_str(&s.name);
            for a in &self.assignments {
                out.push(',');
                if let Some(score) = self.scores.get(&(s.id, a.id)) {
                    out.push_str(&format!("{:.1}", score));
                }
            }
            out.push(',');
            if let Some(avg) = self.average_for_student(s.id) {
                out.push_str(&format!("{:.2}", avg));
            }
            out.push(',');
            if let Some(g) = self.final_grade(s.id) {
                out.push(g);
            }
            out.push('\n');
        }
        out
    }

    pub fn record_score(
        &mut self,
        student_id: u32,
        assignment_id: u32,
        points: f64,
    ) -> Result<(), GradebookError> {
        if self.find_student(student_id).is_none() {
            return Err(GradebookError::StudentNotFound(student_id));
        }
        let assignment = self
            .find_assignment(assignment_id)
            .ok_or(GradebookError::AssignmentNotFound(assignment_id))?;
        if points < 0.0 || points > assignment.max_points {
            return Err(GradebookError::InvalidScore(format!(
                "points {} out of range [0, {}]",
                points, assignment.max_points
            )));
        }
        self.scores.insert((student_id, assignment_id), points);
        Ok(())
    }

    pub fn get_score(&self, student_id: u32, assignment_id: u32) -> Option<f64> {
        self.scores.get(&(student_id, assignment_id)).copied()
    }

    pub fn average_for_student(&self, student_id: u32) -> Option<f64> {
        if self.find_student(student_id).is_none() {
            return None;
        }
        let mut total_points = 0.0;
        let mut total_max = 0.0;
        for assignment in &self.assignments {
            if let Some(score) = self.scores.get(&(student_id, assignment.id)) {
                total_points += score;
                total_max += assignment.max_points;
            }
        }
        if total_max == 0.0 {
            None
        } else {
            Some(total_points / total_max * 100.0)
        }
    }

    pub fn final_grade(&self, student_id: u32) -> Option<char> {
        let avg = self.average_for_student(student_id)?;
        Some(letter_for(avg))
    }

    pub fn class_average(&self, assignment_id: u32) -> Option<f64> {
        if self.find_assignment(assignment_id).is_none() {
            return None;
        }
        let mut sum = 0.0;
        let mut count = 0;
        for student in &self.students {
            if let Some(score) = self.scores.get(&(student.id, assignment_id)) {
                sum += score;
                count += 1;
            }
        }
        if count == 0 {
            None
        } else {
            Some(sum / count as f64)
        }
    }
}

fn letter_for(avg: f64) -> char {
    if avg >= 90.0 {
        'A'
    } else if avg >= 80.0 {
        'B'
    } else if avg >= 70.0 {
        'C'
    } else if avg >= 60.0 {
        'D'
    } else {
        'F'
    }
}
