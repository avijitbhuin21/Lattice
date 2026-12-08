import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEvent, findSeat } from '../src/venue.ts';
import { bookSeats } from '../src/booking.ts';

test('seats in premium rows cost the base price plus the premium', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 3, 2, 2000, {
    premiumRows: 1,
    premiumCents: 500,
  });
  assert.equal(findSeat(event, 'A1')?.priceCents, 2500);
  assert.equal(findSeat(event, 'A2')?.priceCents, 2500);
  assert.equal(findSeat(event, 'B1')?.priceCents, 2000);
  assert.equal(findSeat(event, 'C2')?.priceCents, 2000);
});

test('bookings are charged using the premium prices', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 2, 2, 2000, {
    premiumRows: 1,
    premiumCents: 500,
  });
  const booking = bookSeats(event, ['A1', 'B1'], 'alice@example.com');
  assert.equal(booking.totalCents, 4500);
});

test('without options pricing is unchanged', () => {
  const event = createEvent('ev1', 'Summer Nights', '2030-06-01T19:00:00.000Z', 1, 2, 2000);
  assert.equal(findSeat(event, 'A1')?.priceCents, 2000);
});
