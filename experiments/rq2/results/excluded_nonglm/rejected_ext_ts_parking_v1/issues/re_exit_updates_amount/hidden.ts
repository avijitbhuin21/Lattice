import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/garage.ts';

test('exitCar can be called repeatedly before payment to update amountDue', () => {
  const garage = new ParkingGarage([{ id: 'C1', type: 'compact', occupied: false }]);
  const ticket = garage.parkCar('RETRY1', 'compact', 0);

  const first = garage.exitCar(ticket.id, 30 * 60 * 1000);
  assert.equal(first.amountDue, 5);
  const second = garage.exitCar(ticket.id, 2 * 60 * 60 * 1000);
  assert.equal(second.amountDue, 10);
  assert.equal(garage.getTicket(ticket.id)?.exitTime, 2 * 60 * 60 * 1000);

  garage.payTicket(ticket.id, 10, 3 * 60 * 60 * 1000);
  assert.throws(() => garage.exitCar(ticket.id, 4 * 60 * 60 * 1000), /Ticket already paid: T1/);
});
