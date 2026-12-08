use crate::employee::Employee;
use crate::timesheet::Timesheet;

/// Default number of weekly hours before overtime pay starts (40h).
pub const DEFAULT_WEEKLY_THRESHOLD: f64 = 40.0;

/// Default overtime multiplier (time and a half).
pub const DEFAULT_OVERTIME_MULTIPLIER: f64 = 1.5;

/// The result of paying one employee for one pay run.
#[derive(Debug, Clone, PartialEq)]
pub struct Payslip {
    /// Id of the employee this payslip is for.
    pub employee_id: String,
    /// Hours paid at the base rate.
    pub regular_hours: f64,
    /// Hours paid at the overtime multiplier.
    pub overtime_hours: f64,
    /// `regular_hours * hourly_rate_cents`, truncated to whole cents.
    pub regular_pay_cents: i64,
    /// `overtime_hours * hourly_rate_cents * multiplier`, truncated to whole cents.
    pub overtime_pay_cents: i64,
    /// `regular_pay_cents + overtime_pay_cents`.
    pub gross_pay_cents: i64,
}

/// Errors produced by the payroll engine.
#[derive(Debug, Clone, PartialEq)]
pub enum PayrollError {
    /// A timesheet belongs to a different employee than the one being paid.
    EmployeeMismatch {
        /// Id carried by the timesheet.
        timesheet_id: String,
        /// Id of the employee being paid.
        employee_id: String,
    },
    /// An employee in a batch run had no timesheet at all.
    MissingTimesheet {
        /// Id of the employee without a timesheet.
        employee_id: String,
    },
}

/// The payroll engine: turns employees + timesheets into payslips.
pub struct Payroll {
    overtime_threshold: f64,
    overtime_multiplier: f64,
}

impl Payroll {
    /// Engine with the default 40h weekly threshold and 1.5x overtime.
    pub fn new() -> Payroll {
        Payroll {
            overtime_threshold: DEFAULT_WEEKLY_THRESHOLD,
            overtime_multiplier: DEFAULT_OVERTIME_MULTIPLIER,
        }
    }

    /// Engine with a custom weekly overtime threshold and multiplier.
    pub fn with_overtime(threshold: f64, multiplier: f64) -> Payroll {
        Payroll {
            overtime_threshold: threshold,
            overtime_multiplier: multiplier,
        }
    }

    /// Computes a payslip for `employee` from all the given timesheets.
    ///
    /// Hours are summed across every timesheet; hours beyond the weekly
    /// threshold are paid at the overtime multiplier.
    pub fn compute_payslip(
        &self,
        employee: &Employee,
        timesheets: &[Timesheet],
    ) -> Result<Payslip, PayrollError> {
        let mut total_hours = 0.0;
        for ts in timesheets {
            if ts.employee_id != employee.id {
                return Err(PayrollError::EmployeeMismatch {
                    timesheet_id: ts.employee_id.clone(),
                    employee_id: employee.id.clone(),
                });
            }
            total_hours += ts.total_hours();
        }

        let overtime_hours = (total_hours - self.overtime_threshold).max(0.0);
        let regular_hours = total_hours - overtime_hours;

        let rate = employee.hourly_rate_cents as f64;
        let regular_pay_cents = (regular_hours * rate) as i64;
        let overtime_pay_cents = (overtime_hours * rate * self.overtime_multiplier) as i64;

        Ok(Payslip {
            employee_id: employee.id.clone(),
            regular_hours,
            overtime_hours,
            regular_pay_cents,
            overtime_pay_cents,
            gross_pay_cents: regular_pay_cents + overtime_pay_cents,
        })
    }

    /// Computes one payslip per employee, in the same order as
    /// `employees`. Each employee is paid from every timesheet whose
    /// `employee_id` matches; timesheets matching no employee are
    /// ignored. Fails with `PayrollError::MissingTimesheet` if any
    /// employee has no timesheet at all.
    pub fn compute_for_employees(
        &self,
        employees: &[Employee],
        timesheets: &[Timesheet],
    ) -> Result<Vec<Payslip>, PayrollError> {
        let mut slips = Vec::new();
        for employee in employees {
            let own: Vec<Timesheet> = timesheets
                .iter()
                .filter(|ts| ts.employee_id == employee.id)
                .cloned()
                .collect();
            if own.is_empty() {
                return Err(PayrollError::MissingTimesheet {
                    employee_id: employee.id.clone(),
                });
            }
            slips.push(self.compute_payslip(employee, &own)?);
        }
        Ok(slips)
    }
}
