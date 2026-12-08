import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent } from '../src/venue.ts';
import { bookSeats } from '../src/booking.ts';

test('bookings of four or more seats get a 10 percent discount', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 1000);
  const booking = bookSeats(event, ['A1', 'A2', 'B1', 'B2'], 'alice@example.com');
  assert.equal(booking.discountCents, 400);
  assert.equal(booking.totalCents, 3600);
});

test('bookings of three seats pay full price', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 1000);
  const booking = bookSeats(event, ['A1', 'A2', 'B1'], 'alice@example.com');
  assert.equal(booking.discountCents, 0);
  assert.equal(booking.totalCents, 3000);
});
