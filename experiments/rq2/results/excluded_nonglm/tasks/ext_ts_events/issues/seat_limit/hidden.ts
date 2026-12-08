import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';
import { ValidationError } from '../src/errors.ts';

test('bookSeats rejects bookings of more than 8 seats', () => {
  const sys = new TicketingSystem();
  const seatDefs = Array.from({ length: 10 }, (_, i) => ({ label: `A${i + 1}`, price: 10 }));
  const event = sys.createEvent('Big Show', '2030-05-01T20:00:00.000Z', seatDefs);
  const seatIds = event.seats.slice(0, 9).map((s) => s.id);
  assert.throws(
    () => sys.bookSeats(event.id, seatIds, 'Alice'),
    { constructor: ValidationError, message: 'Cannot book more than 8 seats in a single booking' },
  );
});

test('bookSeats allows exactly 8 seats', () => {
  const sys = new TicketingSystem();
  const seatDefs = Array.from({ length: 10 }, (_, i) => ({ label: `A${i + 1}`, price: 10 }));
  const event = sys.createEvent('Big Show', '2030-05-01T20:00:00.000Z', seatDefs);
  const seatIds = event.seats.slice(0, 8).map((s) => s.id);
  const booking = sys.bookSeats(event.id, seatIds, 'Alice');
  assert.equal(booking.seatIds.length, 8);
});
