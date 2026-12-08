import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';
import { BookingService } from '../src/booking.ts';

test('cancelBooking applies 10% cancellation fee', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 100, ['A1', 'A2']);
  const bookingService = new BookingService(store);
  const booking = bookingService.bookSeats('e1', ['A1', 'A2'], 'Alice');
  assert.equal(booking.totalPrice, 200);
  const refund = bookingService.cancelBooking(booking.id);
  assert.equal(refund.amount, 180);
  assert.equal(booking.totalPrice, 200);
});
