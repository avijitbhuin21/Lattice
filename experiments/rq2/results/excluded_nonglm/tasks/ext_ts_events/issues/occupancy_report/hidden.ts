import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';

test('getEventOccupancy reports booked, available and rate', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 10 },
    { label: 'A2', price: 10 },
    { label: 'A3', price: 10 },
    { label: 'A4', price: 10 },
  ]);
  sys.bookSeats(event.id, [event.seats[0].id], 'Alice');
  const report = sys.getEventOccupancy(event.id);
  assert.deepEqual(report, { total: 4, booked: 1, available: 3, occupancyRate: 0.25 });
});
