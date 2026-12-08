import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent } from '../src/venue.ts';
import { bookSeats, cancelBooking } from '../src/booking.ts';
import { refundBooking, RefundError } from '../src/refunds.ts';

function sampleEvent() {
  return createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2500);
}

test('refundBooking pays back all but the 10 percent fee and marks the booking refunded', () => {
  const event = sampleEvent();
  const booking = bookSeats(event, ['A1', 'A2'], 'alice@example.com');
  const refund = refundBooking(event, booking, 'customer changed plans');
  assert.match(refund.id, /^R\d+$/);
  assert.equal(refund.bookingId, booking.id);
  assert.equal(refund.amountCents, Math.floor(booking.totalCents * 0.9));
  assert.equal(refund.feeCents, booking.totalCents - refund.amountCents);
  assert.equal(refund.reason, 'customer changed plans');
  assert.equal(booking.status, 'refunded');
});

test('refundBooking refuses bookings that are not confirmed', () => {
  const event = sampleEvent();
  const booking = bookSeats(event, ['B1'], 'alice@example.com');
  cancelBooking(event, booking);
  assert.throws(() => refundBooking(event, booking, 'too late'), RefundError);
});
