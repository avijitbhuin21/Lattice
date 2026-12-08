import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/garage.ts';

test('getRevenueBetween sums matching payments by paidAt window', () => {
  const garage = new ParkingGarage([
    { id: 'C1', type: 'compact', occupied: false },
    { id: 'C2', type: 'compact', occupied: false },
  ]);

  const t1 = garage.parkCar('A1', 'compact', 0);
  garage.exitCar(t1.id, 30 * 60 * 1000);
  garage.payTicket(t1.id, 5, 1000);

  const t2 = garage.parkCar('A2', 'compact', 0);
  garage.exitCar(t2.id, 90 * 60 * 1000);
  garage.payTicket(t2.id, 10, 5000);

  assert.equal(garage.getRevenueBetween(0, 1000), 0);
  assert.equal(garage.getRevenueBetween(0, 1001), 5);
  assert.equal(garage.getRevenueBetween(1000, 5000), 5);
  assert.equal(garage.getRevenueBetween(1000, 5001), 15);
  assert.equal(garage.getRevenueBetween(6000, 7000), 0);
  assert.throws(() => garage.getRevenueBetween(10, 9), /endTime cannot be before startTime/);
});
