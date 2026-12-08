import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent } from '../src/venue.ts';
import { bookSeats } from '../src/booking.ts';
import { refundBooking } from '../src/refunds.ts';

test('refunds keep a 10 percent processing fee', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 1500);
  const booking = bookSeats(event, ['A1', 'A2'], 'alice@example.com');
  const refund = refundBooking(event, booking, 'cannot attend');
  assert.equal(refund.amountCents, 2700);
  assert.equal(refund.feeCents, 300);
});

test('the fee is rounded down to whole cents', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 1, 1, 999);
  const booking = bookSeats(event, ['A1'], 'alice@example.com');
  const refund = refundBooking(event, booking, 'cannot attend');
  assert.equal(refund.amountCents, 899);
  assert.equal(refund.feeCents, 100);
});
