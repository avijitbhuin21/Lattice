Pay amounts are truncated with `as i64` today, so 2.5h at 9.99/h loses half a cent. In `Payroll::compute_payslip`, round every pay amount to the nearest cent (f64::round, i.e. half away from zero):

- `let rate = employee.hourly_rate_cents as f64;`
- `regular_pay_cents = (regular_hours * rate).round() as i64`
- `overtime_pay_cents = (overtime_hours * rate * overtime_multiplier).round() as i64`
- `gross_pay_cents` stays `regular_pay_cents + overtime_pay_cents`

Hours, thresholds and all signatures are unchanged.
