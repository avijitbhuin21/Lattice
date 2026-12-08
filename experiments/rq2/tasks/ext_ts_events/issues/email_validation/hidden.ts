import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, availableSeats } from '../src/venue.ts';
import { bookSeats, BookingError } from '../src/booking.ts';

test('bookSeats rejects malformed emails', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 1, 3, 2000);
  assert.throws(() => bookSeats(event, ['A1'], 'not-an-email'), (err) => {
    assert.ok(err instanceof BookingError);
    assert.match(err.message, /invalid email not-an-email/);
    return true;
  });
  assert.throws(() => bookSeats(event, ['A1'], 'foo@bar'), BookingError);
  assert.throws(() => bookSeats(event, ['A1'], 'alice example.com'), BookingError);
  // a rejected request must not book anything
  assert.equal(availableSeats(event).length, 3);
});

test('bookSeats accepts well-formed emails', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 1, 3, 2000);
  const booking = bookSeats(event, ['A1'], 'alice@example.com');
  assert.equal(booking.customerEmail, 'alice@example.com');
});
