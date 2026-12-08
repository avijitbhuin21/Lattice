import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/garage.ts';

test('getAvailableSpotCount counts all or by type', () => {
  const garage = new ParkingGarage([
    { id: 'C1', type: 'compact', occupied: false },
    { id: 'C2', type: 'compact', occupied: true },
    { id: 'L1', type: 'large', occupied: false },
  ]);

  assert.equal(garage.getAvailableSpotCount(), 2);
  assert.equal(garage.getAvailableSpotCount('compact'), 1);
  assert.equal(garage.getAvailableSpotCount('large'), 1);

  const ticket = garage.parkCar('AAA-1', 'compact', 0);
  assert.equal(garage.getAvailableSpotCount(), 1);
  garage.exitCar(ticket.id, 1000);
  garage.payTicket(ticket.id, 5, 1000);
  assert.equal(garage.getAvailableSpotCount('compact'), 1);
});
