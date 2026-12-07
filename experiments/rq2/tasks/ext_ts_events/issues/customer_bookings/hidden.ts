import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';

test('getBookingsByCustomer matches case-insensitively', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 10 },
    { label: 'A2', price: 10 },
    { label: 'A3', price: 10 },
  ]);
  const b1 = sys.bookSeats(event.id, [event.seats[0].id], 'Alice');
  const b2 = sys.bookSeats(event.id, [event.seats[1].id], 'alice');
  sys.bookSeats(event.id, [event.seats[2].id], 'Bob');
  const results = sys.getBookingsByCustomer('ALICE');
  const ids = results.map((b) => b.id).sort();
  assert.deepEqual(ids, [b1.id, b2.id].sort());
});
