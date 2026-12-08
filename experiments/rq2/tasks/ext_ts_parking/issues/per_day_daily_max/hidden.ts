import test from 'node:test';
import assert from 'node:assert/strict';
import { calculateFeeCents } from '../src/rates.ts';

const HOUR = 3600000;

test('daily max applies to each 24-hour block', () => {
  assert.equal(calculateFeeCents(0, 10 * HOUR), 4000);
  assert.equal(calculateFeeCents(0, 24 * HOUR), 4000);
  assert.equal(calculateFeeCents(0, 30 * HOUR), 7000);
  assert.equal(calculateFeeCents(0, 48 * HOUR), 8000);
  assert.equal(calculateFeeCents(0, 50 * HOUR), 9000);
});

test('grace period is still free', () => {
  assert.equal(calculateFeeCents(0, 15 * 60000), 0);
});
