import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';
import { BookingService } from '../src/booking.ts';

test('cancelSeats partially cancels booking and refunds proportionally', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 20, ['A1', 'A2', 'A3', 'A4']);
  const bookingService = new BookingService(store);
  const booking = bookingService.bookSeats('e1', ['A1', 'A2', 'A3', 'A4'], 'Alice');
  assert.equal(booking.totalPrice, 80);
  const refund = bookingService.cancelSeats(booking.id, ['A1', 'A2']);
  assert.equal(refund.amount, 40);
  assert.equal(booking.totalPrice, 40);
  assert.deepEqual([...booking.seatIds].sort(), ['A3', 'A4']);
  assert.equal(booking.status, 'confirmed');
  assert.deepEqual(store.getAvailableSeats('e1'), ['A1', 'A2']);
});

test('cancelSeats cancels entire booking when all seats removed', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 20, ['A1', 'A2']);
  const bookingService = new BookingService(store);
  const booking = bookingService.bookSeats('e1', ['A1', 'A2'], 'Alice');
  bookingService.cancelSeats(booking.id, ['A1', 'A2']);
  assert.equal(booking.status, 'cancelled');
});

test('cancelSeats rejects seat not in booking', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 20, ['A1', 'A2']);
  const bookingService = new BookingService(store);
  const booking = bookingService.bookSeats('e1', ['A1'], 'Alice');
  assert.throws(() => bookingService.cancelSeats(booking.id, ['A2']), /Seat not in booking: A2/);
});
