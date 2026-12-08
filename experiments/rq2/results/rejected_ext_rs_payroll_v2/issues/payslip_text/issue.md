Support wants to paste payslips into emails. Add to `Payslip` in the `payroll` module:

    pub fn to_text(&self, employee_name: &str) -> String

Exact output, six lines separated by a single newline character, no trailing newline:

Line 1: "Payslip for {employee_name} ({employee_id})"
Line 2: two spaces, then "regular hours: " and regular_hours formatted with two decimals
Line 3: two spaces, then "overtime hours: " and overtime_hours with two decimals
Line 4: two spaces, then "regular pay: " and money(regular_pay_cents)
Line 5: two spaces, then "overtime pay: " and money(overtime_pay_cents)
Line 6: two spaces, then "gross pay: " and money(gross_pay_cents)

money(cents) renders as a dollar sign, whole dollars, a dot and exactly two digits of cents, e.g. 18750 becomes "$187.50" and 0 becomes "$0.00". Hours use the {:.2} float format (40 becomes "40.00"). The name comes from the argument, not the payslip. Amounts are never negative.
