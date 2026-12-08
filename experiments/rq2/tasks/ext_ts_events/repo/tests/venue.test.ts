import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, findSeat, availableSeats } from '../src/venue.ts';

function sampleEvent() {
  return createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 3, 2500);
}

test('createEvent builds a row/number seat grid', () => {
  const event = sampleEvent();
  assert.equal(event.id, 'ev1');
  assert.equal(event.name, 'Summer Nights');
  assert.equal(event.seats.length, 6);
  assert.deepEqual(event.seats.map((seat) => seat.id), ['A1', 'A2', 'A3', 'B1', 'B2', 'B3']);
  for (const seat of event.seats) {
    assert.equal(seat.status, 'available');
    assert.equal(seat.priceCents, 2500);
  }
});

test('findSeat looks up seats by id', () => {
  const event = sampleEvent();
  assert.equal(findSeat(event, 'B2')?.row, 'B');
  assert.equal(findSeat(event, 'B2')?.number, 2);
  assert.equal(findSeat(event, 'Z9'), undefined);
});

test('availableSeats excludes booked seats', () => {
  const event = sampleEvent();
  assert.equal(availableSeats(event).length, 6);
  findSeat(event, 'A1')!.status = 'booked';
  const available = availableSeats(event);
  assert.equal(available.length, 5);
  assert.ok(available.every((seat) => seat.id !== 'A1'));
});
