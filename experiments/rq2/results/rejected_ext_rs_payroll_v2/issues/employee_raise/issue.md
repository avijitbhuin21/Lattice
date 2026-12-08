HR needs to apply raises programmatically. Add to `payroll::Employee`:

    pub fn apply_raise(&mut self, percent: f64)

It increases `hourly_rate_cents` by `percent` percent, rounded to the nearest whole cent: `self.hourly_rate_cents = (self.hourly_rate_cents as f64 * (1.0 + percent / 100.0)).round() as i64`. `id` and `name` are unchanged; `percent = 0.0` leaves the rate as is.
