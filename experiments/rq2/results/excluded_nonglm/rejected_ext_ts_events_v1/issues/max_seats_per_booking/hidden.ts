import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';
import { BookingService } from '../src/booking.ts';

test('bookSeats rejects more than 8 seats', () => {
  const store = new EventStore();
  const seatIds = Array.from({ length: 10 }, (_, i) => `A${i + 1}`);
  store.createEvent('e1', 'Concert', 10, seatIds);
  const bookingService = new BookingService(store);
  assert.throws(
    () => bookingService.bookSeats('e1', seatIds.slice(0, 9), 'Alice'),
    /Cannot book more than 8 seats in a single booking/
  );
  assert.deepEqual(store.getAvailableSeats('e1'), seatIds.slice().sort());
});
