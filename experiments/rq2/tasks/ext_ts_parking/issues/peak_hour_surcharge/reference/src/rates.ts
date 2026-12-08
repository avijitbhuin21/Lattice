export const HOURLY_RATE_CENTS = 500;
export const GRACE_PERIOD_MINUTES = 15;
export const DAILY_MAX_CENTS = 4000;
export const PEAK_SURCHARGE_CENTS = 200;

// An entry is during peak hours when its UTC hour is 8..17 inclusive.
export function isPeakEntry(entryAt: number): boolean {
  const hour = Math.floor(entryAt / 3600000) % 24;
  return hour >= 8 && hour <= 17;
}

// Hours billed for a stay: free during the grace period, otherwise
// fractional hours round up to a full hour.
export function billableHours(entryAt: number, exitAt: number): number {
  const minutes = Math.ceil((exitAt - entryAt) / 60000);
  if (minutes <= GRACE_PERIOD_MINUTES) return 0;
  return Math.ceil((exitAt - entryAt) / 3600000);
}

// Fee for a stay, capped at the daily maximum. Peak entries pay a
// surcharge per billable hour.
export function calculateFeeCents(entryAt: number, exitAt: number): number {
  const hours = billableHours(entryAt, exitAt);
  if (hours === 0) return 0;
  const rate = HOURLY_RATE_CENTS + (isPeakEntry(entryAt) ? PEAK_SURCHARGE_CENTS : 0);
  return Math.min(hours * rate, DAILY_MAX_CENTS);
}
