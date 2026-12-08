import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/garage.ts';

test('parkCar validates plate format before spot lookup', () => {
  const emptyGarage = new ParkingGarage([]);
  assert.throws(() => emptyGarage.parkCar('bad plate', 'compact', 0), /Invalid plate: bad plate/);

  const garage = new ParkingGarage([{ id: 'C1', type: 'compact', occupied: false }]);
  assert.throws(() => garage.parkCar('a', 'compact', 0), /Invalid plate: a/);
  assert.throws(() => garage.parkCar('abc-123', 'compact', 0), /Invalid plate: abc-123/);

  const ticket = garage.parkCar('AB-123', 'compact', 0);
  assert.equal(ticket.plate, 'AB-123');
});
