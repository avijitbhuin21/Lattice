import test from 'node:test';
import assert from 'node:assert/strict';
import { PEAK_SURCHARGE_CENTS, calculateFeeCents, isPeakEntry } from '../src/rates.ts';

const HOUR = 3600000;

test('peak surcharge', () => {
  assert.equal(PEAK_SURCHARGE_CENTS, 200);
  assert.equal(isPeakEntry(8 * HOUR), true);
  assert.equal(isPeakEntry(9 * HOUR), true);
  assert.equal(isPeakEntry(17 * HOUR), true);
  assert.equal(isPeakEntry(18 * HOUR), false);
  assert.equal(isPeakEntry(7 * HOUR), false);
  assert.equal(calculateFeeCents(9 * HOUR, 11 * HOUR), 1400);
  assert.equal(calculateFeeCents(0, 2 * HOUR), 1000);
  assert.equal(calculateFeeCents(9 * HOUR, 15 * HOUR), 4000);
});

test('grace period is still free during peak', () => {
  assert.equal(calculateFeeCents(9 * HOUR, 9 * HOUR + 15 * 60000), 0);
});
