Operations wants to run payroll for the whole company at once. Add to `Payroll`:

    pub fn compute_for_employees(&self, employees: &[Employee], timesheets: &[Timesheet]) -> Result<Vec<Payslip>, PayrollError>

1. Exactly one payslip per employee, in the same order as `employees`.
2. Each employee is paid from every timesheet whose `employee_id` equals the employee's id; hours are summed across those timesheets exactly as `compute_payslip` does.
3. If an employee has no matching timesheet at all, return `Err(PayrollError::MissingTimesheet { employee_id })`; add this struct variant to `PayrollError`.
4. Timesheets whose id matches none of the employees are ignored.
