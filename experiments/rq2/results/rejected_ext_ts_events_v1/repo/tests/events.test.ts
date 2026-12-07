import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';

test('createEvent creates event with seats', () => {
  const store = new EventStore();
  const event = store.createEvent('e1', 'Concert', 50, ['A1', 'A2', 'A3']);
  assert.equal(event.id, 'e1');
  assert.equal(event.seats.size, 3);
});

test('createEvent rejects duplicate id', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 50, ['A1']);
  assert.throws(() => store.createEvent('e1', 'Other', 10, ['B1']), /Event already exists: e1/);
});

test('createEvent rejects empty seat list', () => {
  const store = new EventStore();
  assert.throws(() => store.createEvent('e1', 'Concert', 50, []), /at least one seat/);
});

test('getEvent throws for missing event', () => {
  const store = new EventStore();
  assert.throws(() => store.getEvent('missing'), /Event not found: missing/);
});

test('getAvailableSeats returns sorted available seats', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Concert', 50, ['A2', 'A1', 'A3']);
  const available = store.getAvailableSeats('e1');
  assert.deepEqual(available, ['A1', 'A2', 'A3']);
});
