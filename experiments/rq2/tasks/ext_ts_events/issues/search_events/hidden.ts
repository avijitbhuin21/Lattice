import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';

test('findEventsByName performs a case-insensitive substring search', () => {
  const sys = new TicketingSystem();
  sys.createEvent('Jazz Evening', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 10 }]);
  sys.createEvent('Rock Night', '2030-06-01T20:00:00.000Z', [{ label: 'A1', price: 10 }]);
  sys.createEvent('Rock Fest', '2030-07-01T20:00:00.000Z', [{ label: 'A1', price: 10 }]);
  const results = sys.findEventsByName('rock');
  assert.equal(results.length, 2);
  assert.deepEqual(results.map((e) => e.name), ['Rock Fest', 'Rock Night']);
});
