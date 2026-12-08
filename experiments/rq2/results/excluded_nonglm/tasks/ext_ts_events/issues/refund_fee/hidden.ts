import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';

test('cancelBooking applies a 20% fee inside 24 hours of the event', () => {
  const sys = new TicketingSystem();
  const eventDate = new Date('2030-01-10T00:00:00.000Z').toISOString();
  const event = sys.createEvent('Concert', eventDate, [{ label: 'A1', price: 100 }]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id], 'Alice');
  const closeNow = Date.parse('2030-01-09T12:00:00.000Z');
  const result = sys.cancelBooking(booking.id, closeNow);
  assert.equal(result.refundAmount, 80);
  assert.equal(result.booking.status, 'refunded');
});

test('cancelBooking gives a full refund when more than 24 hours before the event', () => {
  const sys = new TicketingSystem();
  const eventDate = new Date('2030-01-10T00:00:00.000Z').toISOString();
  const event = sys.createEvent('Concert', eventDate, [{ label: 'A1', price: 100 }]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id], 'Alice');
  const farNow = Date.parse('2030-01-01T00:00:00.000Z');
  const result = sys.cancelBooking(booking.id, farNow);
  assert.equal(result.refundAmount, 100);
});
