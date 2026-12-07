import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';
import { BookingService } from '../src/booking.ts';

test('per-seat pricing overrides default price', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 10, ['A1', 'A2', 'VIP1'], { VIP1: 100 });
  assert.equal(store.getSeat('e1', 'VIP1').price, 100);
  assert.equal(store.getSeat('e1', 'A1').price, 10);
  const bookingService = new BookingService(store);
  const booking = bookingService.bookSeats('e1', ['A1', 'VIP1'], 'Alice');
  assert.equal(booking.totalPrice, 110);
});
