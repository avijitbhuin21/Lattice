import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, seatSummary } from '../src/venue.ts';
import { bookSeats, cancelBooking } from '../src/booking.ts';

test('seatSummary counts seats by status', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2000);
  assert.deepEqual(seatSummary(event), { total: 6, available: 6, booked: 0 });
});

test('seatSummary reflects bookings and cancellations', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2000);
  const booking = bookSeats(event, ['A1', 'B3'], 'alice@example.com');
  assert.deepEqual(seatSummary(event), { total: 6, available: 4, booked: 2 });
  cancelBooking(event, booking);
  assert.deepEqual(seatSummary(event), { total: 6, available: 6, booked: 0 });
});
