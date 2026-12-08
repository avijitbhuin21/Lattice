export const HOURLY_RATE_CENTS = 500;
export const GRACE_PERIOD_MINUTES = 15;
export const DAILY_MAX_CENTS = 4000;

// Hours billed for a stay: free during the grace period, otherwise
// fractional hours round up to a full hour.
export function billableHours(entryAt: number, exitAt: number): number {
  const minutes = Math.ceil((exitAt - entryAt) / 60000);
  if (minutes <= GRACE_PERIOD_MINUTES) return 0;
  return Math.ceil((exitAt - entryAt) / 3600000);
}

// Fee for a stay. The daily maximum applies to each 24-hour block:
// full days are charged DAILY_MAX_CENTS each, the remaining hours are
// billed hourly (also capped at DAILY_MAX_CENTS).
export function calculateFeeCents(entryAt: number, exitAt: number): number {
  const hours = billableHours(entryAt, exitAt);
  if (hours === 0) return 0;
  const fullDays = Math.floor(hours / 24);
  const remainderHours = hours % 24;
  const remainderFee = Math.min(remainderHours * HOURLY_RATE_CENTS, DAILY_MAX_CENTS);
  return fullDays * DAILY_MAX_CENTS + remainderFee;
}
