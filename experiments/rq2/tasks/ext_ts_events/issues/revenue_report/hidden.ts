import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';

test('getRevenueReport counts only confirmed bookings toward revenue', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 50 },
    { label: 'A2', price: 70 },
  ]);
  const b1 = sys.bookSeats(event.id, [event.seats[0].id], 'Alice');
  sys.bookSeats(event.id, [event.seats[1].id], 'Bob');
  sys.cancelBooking(b1.id);
  const report = sys.getRevenueReport();
  assert.deepEqual(report, { totalRevenue: 70, confirmedBookings: 1, refundedBookings: 1 });
});
