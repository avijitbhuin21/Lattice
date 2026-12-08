import test from 'node:test';
import assert from 'node:assert/strict';
import { Garage, canFit } from '../src/garage.ts';

test('canFit ordering includes motorcycles', () => {
  assert.equal(canFit('motorcycle', 'motorcycle'), true);
  assert.equal(canFit('motorcycle', 'compact'), true);
  assert.equal(canFit('motorcycle', 'standard'), true);
  assert.equal(canFit('motorcycle', 'oversized'), true);
  assert.equal(canFit('compact', 'motorcycle'), false);
  assert.equal(canFit('standard', 'motorcycle'), false);
  assert.equal(canFit('oversized', 'standard'), false);
  assert.equal(canFit('compact', 'compact'), true);
});

test('motorcycle parks in motorcycle spot; car does not fit', () => {
  const g = new Garage([
    { id: 'M1', size: 'motorcycle', occupied: false },
    { id: 'B1', size: 'standard', occupied: true },
  ]);
  const m = g.park('MOTO-1', 'motorcycle', 0);
  assert.equal(m.spotId, 'M1');
  assert.throws(() => g.park('CAR-1', 'standard', 0), /NoAvailableSpot/);
});
