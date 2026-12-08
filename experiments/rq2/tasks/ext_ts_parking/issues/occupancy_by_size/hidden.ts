import test from 'node:test';
import assert from 'node:assert/strict';
import { Garage, occupancyBySize } from '../src/garage.ts';

test('occupancyBySize counts by spot size', () => {
  const g = new Garage([
    { id: 'A1', size: 'compact', occupied: false },
    { id: 'B1', size: 'standard', occupied: false },
    { id: 'B2', size: 'standard', occupied: false },
    { id: 'C1', size: 'oversized', occupied: false },
  ]);
  g.park('P-1', 'standard', 0);
  const report = occupancyBySize(g);
  assert.deepEqual(report.standard, { total: 2, occupied: 1 });
  assert.deepEqual(report.compact, { total: 1, occupied: 0 });
  assert.deepEqual(report.oversized, { total: 1, occupied: 0 });
});
