import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/garage.ts';

test('compact requests can overflow into large spots and are billed at large rate', () => {
  const garage = new ParkingGarage([
    { id: 'C1', type: 'compact', occupied: true },
    { id: 'L1', type: 'large', occupied: false },
  ]);

  const ticket = garage.parkCar('OVER-1', 'compact', 0);
  assert.equal(ticket.spotId, 'L1');

  const exited = garage.exitCar(ticket.id, 30 * 60 * 1000);
  assert.equal(exited.amountDue, 8);

  const noLarge = new ParkingGarage([{ id: 'C1', type: 'compact', occupied: false }]);
  assert.throws(() => noLarge.parkCar('TRK1', 'large', 0), /No available large spots/);
});
