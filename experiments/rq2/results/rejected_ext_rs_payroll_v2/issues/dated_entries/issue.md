Auditing needs to know which day each timesheet entry is for. Extend the `timesheet` module:

1. New public struct `TimesheetEntry { pub date: String, pub hours: f64 }` deriving Debug, Clone and PartialEq, re-exported at the crate root so `payroll::TimesheetEntry` works. `date` uses the "YYYY-MM-DD" format.
2. `Timesheet::add_dated_day(&mut self, date: &str, hours: f64)` records one dated day. Its hours are also appended to `daily_hours`, so `total_hours` stays correct.
3. `Timesheet::dated_entries(&self) -> Vec<TimesheetEntry>` returns the dated entries in insertion order. Days added with plain `add_day` are not included.
4. Existing API and behavior (`add_day`, `daily_hours`, `total_hours`) are unchanged.
