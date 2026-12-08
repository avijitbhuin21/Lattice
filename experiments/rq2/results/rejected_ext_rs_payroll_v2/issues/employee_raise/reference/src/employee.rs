/// An employee record used by the payroll engine.
#[derive(Debug, Clone, PartialEq)]
pub struct Employee {
    /// Unique identifier, e.g. "E1".
    pub id: String,
    /// Display name used on payslips.
    pub name: String,
    /// Hourly rate in whole cents, e.g. 2500 = $25.00 per hour.
    pub hourly_rate_cents: i64,
}

impl Employee {
    /// Creates an employee with the given id, name and hourly rate in cents.
    pub fn new(id: &str, name: &str, hourly_rate_cents: i64) -> Employee {
        Employee {
            id: id.to_string(),
            name: name.to_string(),
            hourly_rate_cents,
        }
    }

    /// Increases the hourly rate by `percent` percent, rounded to the
    /// nearest whole cent.
    pub fn apply_raise(&mut self, percent: f64) {
        let factor = 1.0 + percent / 100.0;
        self.hourly_rate_cents = (self.hourly_rate_cents as f64 * factor).round() as i64;
    }
}
