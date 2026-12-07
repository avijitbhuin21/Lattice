import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';
import { BookingService } from '../src/booking.ts';

function setup() {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 25, ['A1', 'A2', 'A3']);
  const bookingService = new BookingService(store);
  return { store, bookingService };
}

test('bookSeats creates booking and marks seats booked', () => {
  const { store, bookingService } = setup();
  const booking = bookingService.bookSeats('e1', ['A1', 'A2'], 'Alice');
  assert.equal(booking.totalPrice, 50);
  assert.equal(booking.status, 'confirmed');
  assert.deepEqual(store.getAvailableSeats('e1'), ['A3']);
});

test('bookSeats rejects already booked seat', () => {
  const { bookingService } = setup();
  bookingService.bookSeats('e1', ['A1'], 'Alice');
  assert.throws(() => bookingService.bookSeats('e1', ['A1'], 'Bob'), /Seat already booked: A1/);
});

test('bookSeats rejects duplicate seat in request', () => {
  const { bookingService } = setup();
  assert.throws(() => bookingService.bookSeats('e1', ['A1', 'A1'], 'Alice'), /Duplicate seat in request: A1/);
});

test('cancelBooking frees seats and issues a 90% refund', () => {
  const { store, bookingService } = setup();
  const booking = bookingService.bookSeats('e1', ['A1', 'A2'], 'Alice');
  const refund = bookingService.cancelBooking(booking.id);
  assert.equal(refund.amount, 45);
  assert.deepEqual(store.getAvailableSeats('e1'), ['A1', 'A2', 'A3']);
  assert.equal(bookingService.getBooking(booking.id).status, 'cancelled');
});

test('cancelBooking rejects already cancelled booking', () => {
  const { bookingService } = setup();
  const booking = bookingService.bookSeats('e1', ['A1'], 'Alice');
  bookingService.cancelBooking(booking.id);
  assert.throws(() => bookingService.cancelBooking(booking.id), /already cancelled/);
});

test('getBooking throws for missing booking', () => {
  const { bookingService } = setup();
  assert.throws(() => bookingService.getBooking('nope'), /Booking not found: nope/);
});
