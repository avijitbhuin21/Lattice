import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, availableSeats } from '../src/venue.ts';

test('availableSeats filters by row', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 3, 4, 2000);
  const rowA = availableSeats(event, { row: 'A' });
  assert.deepEqual(rowA.map((seat) => seat.id), ['A1', 'A2', 'A3', 'A4']);
});

test('availableSeats filters by maximum price', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 2, 2000);
  assert.equal(availableSeats(event, { maxPriceCents: 2000 }).length, 4);
  assert.equal(availableSeats(event, { maxPriceCents: 1500 }).length, 0);
});

test('filters combine and booked seats stay excluded', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 2, 2000);
  event.seats[0].status = 'booked'; // A1
  const result = availableSeats(event, { row: 'A', maxPriceCents: 2000 });
  assert.deepEqual(result.map((seat) => seat.id), ['A2']);
});

test('no options means no filtering', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 2, 2000);
  assert.equal(availableSeats(event).length, 4);
});
