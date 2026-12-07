import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';
import { ValidationError } from '../src/errors.ts';

test('cancelSeats partially refunds a booking', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 30 },
    { label: 'A2', price: 40 },
  ]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id, event.seats[1].id], 'Dana');
  const updated = sys.cancelSeats(booking.id, [event.seats[0].id]);
  assert.equal(updated.status, 'confirmed');
  assert.equal(updated.totalPrice, 40);
  assert.deepEqual(updated.seatIds, [event.seats[1].id]);
  const available = sys.listAvailableSeats(event.id);
  assert.equal(available.length, 1);
  assert.equal(available[0].id, event.seats[0].id);
});

test('cancelSeats refunds entire booking when all seats cancelled', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 30 }]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id], 'Dana');
  const updated = sys.cancelSeats(booking.id, [event.seats[0].id]);
  assert.equal(updated.status, 'refunded');
  assert.equal(updated.totalPrice, 0);
});

test('cancelSeats rejects seat ids not part of the booking', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 30 },
    { label: 'A2', price: 40 },
  ]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id], 'Dana');
  assert.throws(() => sys.cancelSeats(booking.id, [event.seats[1].id]), ValidationError);
});
