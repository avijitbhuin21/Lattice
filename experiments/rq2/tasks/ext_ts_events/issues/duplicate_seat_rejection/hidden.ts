import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, availableSeats } from '../src/venue.ts';
import { bookSeats, BookingError } from '../src/booking.ts';

test('bookSeats rejects duplicate seats in one request', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2000);
  assert.throws(() => bookSeats(event, ['A1', 'B2', 'A1'], 'alice@example.com'), (err) => {
    assert.ok(err instanceof BookingError);
    assert.match(err.message, /duplicate seat A1/);
    return true;
  });
  // the rejected request must not book anything
  assert.equal(availableSeats(event).length, 6);
});

test('distinct seats are still bookable in one request', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2000);
  const booking = bookSeats(event, ['A1', 'B2'], 'alice@example.com');
  assert.deepEqual(booking.seatIds, ['A1', 'B2']);
  assert.equal(booking.totalCents, 4000);
});
