import type { SpotType } from './models.ts';

const HOURLY_RATES: Record<SpotType, number> = {
  compact: 5,
  large: 8,
};

export function getHourlyRate(type: SpotType): number {
  return HOURLY_RATES[type];
}

export function calculateFee(type: SpotType, entryTime: number, exitTime: number): number {
  if (exitTime < entryTime) {
    throw new Error('exitTime cannot be before entryTime');
  }

  const durationMs = exitTime - entryTime;
  const hours = Math.max(1, Math.ceil(durationMs / (60 * 60 * 1000)));
  return hours * getHourlyRate(type);
}
