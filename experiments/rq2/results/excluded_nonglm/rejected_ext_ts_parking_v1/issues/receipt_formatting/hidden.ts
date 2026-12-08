import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/garage.ts';

test('getReceipt returns exact paid receipt format', () => {
  const garage = new ParkingGarage([{ id: 'L1', type: 'large', occupied: false }]);
  const ticket = garage.parkCar('TRUCK1', 'large', 0);

  assert.throws(() => garage.getReceipt(ticket.id), /Receipt unavailable for unpaid ticket: T1/);
  garage.exitCar(ticket.id, 61 * 60 * 1000);
  assert.throws(() => garage.getReceipt(ticket.id), /Receipt unavailable for unpaid ticket: T1/);
  garage.payTicket(ticket.id, 16, 9999);

  assert.equal(
    garage.getReceipt(ticket.id),
    'Ticket: T1\nPlate: TRUCK1\nSpot: L1\nDurationHours: 2\nAmountPaid: 16'
  );
  assert.throws(() => garage.getReceipt('T999'), /Ticket not found: T999/);
});
