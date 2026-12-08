import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage, calculateFee, getHourlyRate } from '../src/index.ts';

function createGarage() {
  return new ParkingGarage([
    { id: 'C1', type: 'compact', occupied: false },
    { id: 'C2', type: 'compact', occupied: false },
    { id: 'L1', type: 'large', occupied: false },
  ]);
}

test('hourly rates and minimum one hour billing', () => {
  assert.equal(getHourlyRate('compact'), 5);
  assert.equal(getHourlyRate('large'), 8);
  assert.equal(calculateFee('compact', 0, 30 * 60 * 1000), 5);
  assert.equal(calculateFee('large', 0, 61 * 60 * 1000), 16);
});

test('park, exit, and pay releases the spot', () => {
  const garage = createGarage();
  const ticket = garage.parkCar('ABC-123', 'compact', 0);

  assert.equal(ticket.id, 'T1');
  assert.equal(ticket.spotId, 'C1');

  const exited = garage.exitCar(ticket.id, 90 * 60 * 1000);
  assert.equal(exited.amountDue, 10);
  assert.equal(garage.listSpots().find((s) => s.id === 'C1')?.occupied, true);

  const payment = garage.payTicket(ticket.id, 10, 2 * 60 * 60 * 1000, 'card');
  assert.deepEqual(payment, { ticketId: 'T1', amount: 10, paidAt: 2 * 60 * 60 * 1000, method: 'card' });
  assert.equal(garage.listSpots().find((s) => s.id === 'C1')?.occupied, false);
  assert.equal(garage.getTicket(ticket.id)?.status, 'paid');
});

test('errors for missing spots and incorrect payments', () => {
  const garage = new ParkingGarage([{ id: 'L1', type: 'large', occupied: false }]);

  assert.throws(() => garage.parkCar('SMALL-1', 'compact', 0), /No available compact spots/);

  const ticket = garage.parkCar('BIG-1', 'large', 0);
  assert.throws(() => garage.payTicket(ticket.id, 8, 1000, 'cash'), /not ready for payment/);

  garage.exitCar(ticket.id, 30 * 60 * 1000);
  assert.throws(() => garage.payTicket(ticket.id, 7, 1000, 'cash'), /Incorrect payment amount: expected 8/);
});
