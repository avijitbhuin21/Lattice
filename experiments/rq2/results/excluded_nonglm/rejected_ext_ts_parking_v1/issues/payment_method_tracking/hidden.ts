import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/index.ts';

test('payTicket stores payment method', () => {
  const garage = new ParkingGarage([{ id: 'C1', type: 'compact', occupied: false }]);
  const ticket = garage.parkCar('ABC-1', 'compact', 0);
  garage.exitCar(ticket.id, 30 * 60 * 1000);

  const payment = garage.payTicket(ticket.id, 5, 2000, 'card');
  assert.deepEqual(payment, { ticketId: ticket.id, amount: 5, paidAt: 2000, method: 'card' });
  assert.deepEqual(garage.getPayments(), [{ ticketId: ticket.id, amount: 5, paidAt: 2000, method: 'card' }]);
});
