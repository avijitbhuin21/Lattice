A mistyped -8.0 currently produces negative pay. Make `Payroll::compute_payslip` validate hours:

1. Add a unit variant `NegativeHours` to `PayrollError`.
2. `compute_payslip` returns `Err(PayrollError::NegativeHours)` if any day entry in any supplied timesheet is below 0.0.
3. The check runs timesheet by timesheet, immediately after the existing employee-id mismatch check for that timesheet, before any pay is computed.
4. Zero hours stay valid. The `Timesheet` type itself is unchanged.
