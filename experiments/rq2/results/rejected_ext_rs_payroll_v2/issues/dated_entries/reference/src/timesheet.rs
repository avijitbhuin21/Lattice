/// One dated entry on a timesheet.
#[derive(Debug, Clone, PartialEq)]
pub struct TimesheetEntry {
    /// Day the work was performed, formatted "YYYY-MM-DD".
    pub date: String,
    /// Hours worked that day.
    pub hours: f64,
}

/// A timesheet: the hours one employee worked, one entry per worked day.
#[derive(Debug, Clone, PartialEq)]
pub struct Timesheet {
    /// Must match `Employee::id` of the employee being paid.
    pub employee_id: String,
    /// Hours worked on each day, in the order they were added.
    pub daily_hours: Vec<f64>,
    /// Dated entries, in the order they were added.
    dated: Vec<TimesheetEntry>,
}

impl Timesheet {
    /// Creates an empty timesheet for the given employee id.
    pub fn new(employee_id: &str) -> Timesheet {
        Timesheet {
            employee_id: employee_id.to_string(),
            daily_hours: Vec::new(),
            dated: Vec::new(),
        }
    }

    /// Records one day of work.
    pub fn add_day(&mut self, hours: f64) {
        self.daily_hours.push(hours);
    }

    /// Records one dated day of work. The hours are also appended to
    /// `daily_hours` so totals stay consistent.
    pub fn add_dated_day(&mut self, date: &str, hours: f64) {
        self.daily_hours.push(hours);
        self.dated.push(TimesheetEntry {
            date: date.to_string(),
            hours,
        });
    }

    /// The dated entries recorded via `add_dated_day`, in insertion order.
    /// Days added with `add_day` are not included.
    pub fn dated_entries(&self) -> Vec<TimesheetEntry> {
        self.dated.clone()
    }

    /// Total hours across all recorded days.
    pub fn total_hours(&self) -> f64 {
        self.daily_hours.iter().sum()
    }
}
