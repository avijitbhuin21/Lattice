import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';
import { BookingService } from '../src/booking.ts';

test('bookSeats rejects empty customer name', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 10, ['A1']);
  const bookingService = new BookingService(store);
  assert.throws(() => bookingService.bookSeats('e1', ['A1'], '   '), /Customer name is required/);
  assert.deepEqual(store.getAvailableSeats('e1'), ['A1']);
});
