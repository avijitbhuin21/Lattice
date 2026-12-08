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
    /// Flat tax withheld from the gross amount (0 when no tax rate is set).
    pub tax_cents: i64,
    /// `gross_pay_cents - tax_cents`.
    pub net_pay_cents: i64,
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
    overtime_threshold: f64,
    overtime_multiplier: f64,
    /// Fraction of gross pay withheld as tax (0.2 = 20%). 0.0 = no tax.
    tax_rate: f64,
}

impl Payroll {
    /// Engine with the default 40h weekly threshold, 1.5x overtime, no tax.
    pub fn new() -> Payroll {
        Payroll {
            overtime_threshold: DEFAULT_WEEKLY_THRESHOLD,
            overtime_multiplier: DEFAULT_OVERTIME_MULTIPLIER,
            tax_rate: 0.0,
        }
    }

    /// Engine with a custom weekly overtime threshold and multiplier, no tax.
    pub fn with_overtime(threshold: f64, multiplier: f64) -> Payroll {
        Payroll {
            overtime_threshold: threshold,
            overtime_multiplier: multiplier,
            tax_rate: 0.0,
        }
    }

    /// Engine with the default overtime settings and a flat tax rate
    /// expressed as a fraction of gross pay (0.2 = 20%).
    pub fn with_tax_rate(rate: f64) -> Payroll {
        Payroll {
            overtime_threshold: DEFAULT_WEEKLY_THRESHOLD,
            overtime_multiplier: DEFAULT_OVERTIME_MULTIPLIER,
            tax_rate: rate,
        }
    }

    /// Computes a payslip for `employee` from all the given timesheets.
    ///
    /// Hours are summed across every timesheet; hours beyond the weekly
    /// threshold are paid at the overtime multiplier. Tax (if configured)
    /// is withheld from the resulting gross amount.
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
        let gross_pay_cents = regular_pay_cents + overtime_pay_cents;

        let tax_cents = (gross_pay_cents as f64 * self.tax_rate).round() as i64;
        let net_pay_cents = gross_pay_cents - tax_cents;

        Ok(Payslip {
            employee_id: employee.id.clone(),
            regular_hours,
            overtime_hours,
            regular_pay_cents,
            overtime_pay_cents,
            gross_pay_cents,
            tax_cents,
            net_pay_cents,
        })
    }
}
