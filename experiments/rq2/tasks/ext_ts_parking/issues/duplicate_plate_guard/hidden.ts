import test from 'node:test';
import assert from 'node:assert/strict';
import { Garage } from '../src/garage.ts';

const HOUR = 3600000;

test('duplicate active plate is rejected', () => {
  const g = new Garage([
    { id: 'B1', size: 'standard', occupied: false },
    { id: 'B2', size: 'standard', occupied: false },
  ]);
  const t = g.park('DUP-1', 'standard', 0);
  assert.throws(() => g.park('DUP-1', 'standard', 0), /DuplicateVehicle/);
  assert.equal(g.findVehicleByPlate('DUP-1')?.id, t.id);
  assert.equal(g.findVehicleByPlate('NOPE'), null);
});

test('plate can re-enter after exit', () => {
  const g = new Garage([{ id: 'B1', size: 'standard', occupied: false }]);
  const t = g.park('DUP-1', 'standard', 0);
  g.exit(t.id, HOUR);
  assert.equal(g.findVehicleByPlate('DUP-1'), null);
  const t2 = g.park('DUP-1', 'standard', 2 * HOUR);
  assert.equal(t2.spotId, 'B1');
});
