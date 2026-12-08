import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, findSeat, availableSeats } from '../src/venue.ts';
import { bookSeats } from '../src/booking.ts';
import { refundBooking } from '../src/refunds.ts';

test('refunding puts the seats back to available', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2000);
  const booking = bookSeats(event, ['A1', 'B2'], 'alice@example.com');
  refundBooking(event, booking, 'cannot attend');
  assert.equal(findSeat(event, 'A1')?.status, 'available');
  assert.equal(findSeat(event, 'B2')?.status, 'available');
  assert.equal(availableSeats(event).length, 6);
});

test('a refunded seat can be booked by someone else', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 1, 2, 2000);
  const first = bookSeats(event, ['A1'], 'alice@example.com');
  refundBooking(event, first, 'cannot attend');
  const second = bookSeats(event, ['A1'], 'bob@example.com');
  assert.equal(second.customerEmail, 'bob@example.com');
});
