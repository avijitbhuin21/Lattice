import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';
import { ConflictError } from '../src/errors.ts';

test('holdSeat blocks booking until the hold expires', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 20 }]);
  const seatId = event.seats[0].id;
  sys.holdSeat(event.id, seatId, 1000, 1000);
  assert.throws(() => sys.bookSeats(event.id, [seatId], 'Eve', 1500), ConflictError);
  const booking = sys.bookSeats(event.id, [seatId], 'Eve', 2500);
  assert.equal(booking.status, 'confirmed');
});

test('holdSeat rejects holding a seat that is already booked', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 20 }]);
  const seatId = event.seats[0].id;
  sys.bookSeats(event.id, [seatId], 'Eve', 0);
  assert.throws(() => sys.holdSeat(event.id, seatId, 1000, 10), ConflictError);
});
