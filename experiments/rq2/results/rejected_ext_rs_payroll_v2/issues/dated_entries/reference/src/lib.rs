//! A tiny payroll engine: employees, timesheets, overtime and payslips.

pub mod employee;
pub mod payroll;
pub mod timesheet;

pub use employee::Employee;
pub use payroll::{Payroll, PayrollError, Payslip};
pub use timesheet::{Timesheet, TimesheetEntry};
