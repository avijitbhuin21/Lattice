use crate::employee::Employee;
use crate::timesheet::Timesheet;

/// Default number of weekly hours before overtime pay starts (40h).
pub const DEFAULT_WEEKLY_THRESHOLD: f64 = 40.0;

/// Default overtime multiplier (time and a half).
pub const DEFAULT_OVERTIME_MULTIPLIER: f64 = 1.5;

/// How overtime hours are determined for a pay run.
#[derive(Debug, Clone, PartialEq)]
pub enum OvertimePolicy {
    /// Hours beyond the threshold across the summed week are overtime.
    WeeklyThreshold(f64),
    /// Hours beyond the threshold on each individual day entry are
    /// overtime, even if the week as a whole stays under a weekly cap.
    DailyThreshold(f64),
}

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
}

/// The payroll engine: turns employees + timesheets into payslips.
pub struct Payroll {
    policy: OvertimePolicy,
    overtime_multiplier: f64,
}

impl Payroll {
    /// Engine with the default weekly 40h threshold and 1.5x overtime.
    pub fn new() -> Payroll {
        Payroll {
            policy: OvertimePolicy::WeeklyThreshold(DEFAULT_WEEKLY_THRESHOLD),
            overtime_multiplier: DEFAULT_OVERTIME_MULTIPLIER,
        }
    }

    /// Engine with a custom weekly overtime threshold and multiplier.
    pub fn with_overtime(threshold: f64, multiplier: f64) -> Payroll {
        Payroll {
            policy: OvertimePolicy::WeeklyThreshold(threshold),
            overtime_multiplier: multiplier,
        }
    }

    /// Engine with a custom overtime policy and the default 1.5x multiplier.
    pub fn with_policy(policy: OvertimePolicy) -> Payroll {
        Payroll {
            policy,
            overtime_multiplier: DEFAULT_OVERTIME_MULTIPLIER,
        }
    }

    /// Computes a payslip for `employee` from all the given timesheets.
    ///
    /// Hours are summed across every timesheet; overtime hours are
    /// determined by the configured `OvertimePolicy` and paid at the
    /// overtime multiplier.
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

        let (overtime_hours, regular_hours) = match &self.policy {
            OvertimePolicy::WeeklyThreshold(threshold) => {
                let ot = (total_hours - *threshold).max(0.0);
                (ot, total_hours - ot)
            }
            OvertimePolicy::DailyThreshold(threshold) => {
                let mut ot = 0.0;
                for ts in timesheets {
                    for &h in &ts.daily_hours {
                        ot += (h - *threshold).max(0.0);
                    }
                }
                (ot, total_hours - ot)
            }
        };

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
}
