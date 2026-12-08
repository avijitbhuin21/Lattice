Some placements require overtime past a daily cap, not just a weekly threshold. Add to the `payroll` module:

1. `pub enum OvertimePolicy { WeeklyThreshold(f64), DailyThreshold(f64) }` deriving Debug, Clone and PartialEq, re-exported at the crate root so `payroll::OvertimePolicy` works.
2. `pub fn with_policy(policy: OvertimePolicy) -> Payroll` on `Payroll`, which uses the default 1.5x overtime multiplier.
3. Semantics: with `WeeklyThreshold(t)`, `overtime_hours = max(0, total_hours - t)` (the current behavior). With `DailyThreshold(d)`, `overtime_hours` is the sum of `max(0, hours - d)` over every day entry of every supplied timesheet, and `regular_hours = total_hours - overtime_hours`.
4. `Payroll::new()` and `Payroll::with_overtime(threshold, multiplier)` must keep exactly today's weekly behavior.
