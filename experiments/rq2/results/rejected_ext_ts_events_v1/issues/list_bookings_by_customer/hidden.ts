import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';
import { BookingService } from '../src/booking.ts';

test('listBookingsByCustomer returns matching bookings sorted by creation time', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 10, ['A1', 'A2', 'A3']);
  const bookingService = new BookingService(store);
  const b1 = bookingService.bookSeats('e1', ['A1'], 'Alice');
  const b2 = bookingService.bookSeats('e1', ['A2'], 'Bob');
  const b3 = bookingService.bookSeats('e1', ['A3'], 'Alice');
  bookingService.cancelBooking(b3.id);
  const aliceBookings = bookingService.listBookingsByCustomer('Alice');
  assert.equal(aliceBookings.length, 2);
  assert.deepEqual(aliceBookings.map((b) => b.id), [b1.id, b3.id]);
  assert.equal(aliceBookings[1].status, 'cancelled');
  assert.equal(bookingService.listBookingsByCustomer('Bob').length, 1);
  assert.equal(bookingService.listBookingsByCustomer('Carol').length, 0);
});
