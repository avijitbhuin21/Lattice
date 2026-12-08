Finance needs net pay on every payslip. Add flat tax withholding to the payroll engine:

1. Add two public fields to `payroll::Payslip`: `tax_cents: i64` and `net_pay_cents: i64`. `net_pay_cents` must always equal `gross_pay_cents - tax_cents`.
2. Add `pub fn with_tax_rate(rate: f64) -> Payroll` on `Payroll`. `rate` is the fraction of gross pay withheld as tax (0.2 means 20%). It keeps the default overtime settings (40h weekly threshold, 1.5x multiplier).
3. Tax is computed after overtime: `tax_cents = (gross_pay_cents as f64 * rate).round() as i64`.
4. `Payroll::new()` and `Payroll::with_overtime(..)` keep their current meaning of "no tax": payslips they produce have `tax_cents == 0` and `net_pay_cents == gross_pay_cents`.

Do not change any other public API.
