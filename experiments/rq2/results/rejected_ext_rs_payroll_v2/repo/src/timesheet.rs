/// A timesheet: the hours one employee worked, one entry per worked day.
#[derive(Debug, Clone, PartialEq)]
pub struct Timesheet {
    /// Must match `Employee::id` of the employee being paid.
    pub employee_id: String,
    /// Hours worked on each day, in the order they were added.
    pub daily_hours: Vec<f64>,
}

impl Timesheet {
    /// Creates an empty timesheet for the given employee id.
    pub fn new(employee_id: &str) -> Timesheet {
        Timesheet {
            employee_id: employee_id.to_string(),
            daily_hours: Vec::new(),
        }
    }

    /// Records one day of work.
    pub fn add_day(&mut self, hours: f64) {
        self.daily_hours.push(hours);
    }

    /// Total hours across all recorded days.
    pub fn total_hours(&self) -> f64 {
        self.daily_hours.iter().sum()
    }
}
