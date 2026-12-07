import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';

test('getEventOccupancy reports booking stats', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 10, ['A1', 'A2', 'A3']);
  const seat = store.getSeat('e1', 'A1');
  seat.status = 'booked';
  const occ = store.getEventOccupancy('e1');
  assert.deepEqual(occ, { eventId: 'e1', totalSeats: 3, bookedSeats: 1, availableSeats: 2, occupancyRate: 33.33 });
});

test('getEventOccupancy throws for missing event', () => {
  const store = new EventStore();
  assert.throws(() => store.getEventOccupancy('missing'), /Event not found: missing/);
});
