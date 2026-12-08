import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, findSeat, availableSeats } from '../src/venue.ts';
import { bookSeats, cancelBooking, BookingError } from '../src/booking.ts';

function sampleEvent() {
  return createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2500);
}

test('bookSeats marks seats booked and records the total', () => {
  const event = sampleEvent();
  const booking = bookSeats(event, ['A1', 'B2'], 'alice@example.com');
  assert.equal(booking.eventId, 'ev1');
  assert.deepEqual(booking.seatIds, ['A1', 'B2']);
  assert.equal(booking.customerEmail, 'alice@example.com');
  assert.equal(booking.status, 'confirmed');
  assert.equal(booking.totalCents, 5000);
  assert.match(booking.id, /^B\d+$/);
  assert.equal(findSeat(event, 'A1')?.status, 'booked');
  assert.equal(findSeat(event, 'B2')?.status, 'booked');
  assert.equal(availableSeats(event).length, 4);
});

test('bookSeats rejects unknown seats without booking anything', () => {
  const event = sampleEvent();
  assert.throws(() => bookSeats(event, ['A1', 'Z9'], 'alice@example.com'), BookingError);
  assert.equal(availableSeats(event).length, 6);
});

test('bookSeats rejects unavailable seats', () => {
  const event = sampleEvent();
  bookSeats(event, ['A1'], 'alice@example.com');
  assert.throws(() => bookSeats(event, ['A1'], 'bob@example.com'), /not available/);
});

test('bookSeats rejects an empty seat list', () => {
  const event = sampleEvent();
  assert.throws(() => bookSeats(event, [], 'alice@example.com'), /no seats/);
});

test('cancelBooking releases the seats', () => {
  const event = sampleEvent();
  const booking = bookSeats(event, ['A1', 'A2'], 'alice@example.com');
  cancelBooking(event, booking);
  assert.equal(booking.status, 'cancelled');
  assert.equal(findSeat(event, 'A1')?.status, 'available');
  assert.equal(findSeat(event, 'A2')?.status, 'available');
});

test('cancelBooking refuses bookings that are not confirmed', () => {
  const event = sampleEvent();
  const booking = bookSeats(event, ['B1'], 'alice@example.com');
  cancelBooking(event, booking);
  assert.throws(() => cancelBooking(event, booking), BookingError);
});
