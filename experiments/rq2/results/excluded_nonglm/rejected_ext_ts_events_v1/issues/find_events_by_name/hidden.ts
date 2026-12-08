import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EventStore } from '../src/events.ts';

test('findEventsByName does case-insensitive substring match', () => {
  const store = new EventStore();
  store.createEvent('e1', 'Rock Concert', 10, ['A1']);
  store.createEvent('e2', 'Jazz Night', 10, ['B1']);
  store.createEvent('e3', 'Rock Festival', 10, ['C1']);
  const results = store.findEventsByName('rock');
  assert.deepEqual(results.map((e) => e.id), ['e1', 'e3']);
  assert.equal(store.findEventsByName('').length, 3);
  assert.equal(store.findEventsByName('xyz').length, 0);
});
