import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TicketingSystem } from '../src/ticketing.ts';
import { NotFoundError, ValidationError, ConflictError } from '../src/errors.ts';

test('createEvent creates an event with seats', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Rock Night', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 50 },
    { label: 'A2', price: 50 },
  ]);
  assert.equal(event.name, 'Rock Night');
  assert.equal(event.seats.length, 2);
  assert.equal(event.seats[0].status, 'available');
});

test('createEvent rejects empty name', () => {
  const sys = new TicketingSystem();
  assert.throws(() => sys.createEvent('', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 10 }]), ValidationError);
});

test('createEvent rejects duplicate seat labels', () => {
  const sys = new TicketingSystem();
  assert.throws(
    () =>
      sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
        { label: 'A1', price: 10 },
        { label: 'A1', price: 10 },
      ]),
    ValidationError,
  );
});

test('listAvailableSeats returns only available seats', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 10 },
    { label: 'A2', price: 10 },
  ]);
  sys.bookSeats(event.id, [event.seats[0].id], 'Alice');
  const available = sys.listAvailableSeats(event.id);
  assert.equal(available.length, 1);
  assert.equal(available[0].id, event.seats[1].id);
});

test('bookSeats creates a confirmed booking with correct total price', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 25 },
    { label: 'A2', price: 35 },
  ]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id, event.seats[1].id], 'Bob');
  assert.equal(booking.status, 'confirmed');
  assert.equal(booking.totalPrice, 60);
  assert.equal(booking.customerName, 'Bob');
});

test('bookSeats rejects already booked seats', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 25 }]);
  sys.bookSeats(event.id, [event.seats[0].id], 'Bob');
  assert.throws(() => sys.bookSeats(event.id, [event.seats[0].id], 'Carl'), ConflictError);
});

test('bookSeats rejects duplicate seat ids in the same request', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 25 },
  ]);
  assert.throws(
    () => sys.bookSeats(event.id, [event.seats[0].id, event.seats[0].id], 'Bob'),
    ValidationError,
  );
});

test('cancelBooking refunds seats back to available', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 25 }]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id], 'Bob');
  const cancelled = sys.cancelBooking(booking.id);
  assert.equal(cancelled.booking.status, 'refunded');
  const available = sys.listAvailableSeats(event.id);
  assert.equal(available.length, 1);
});

test('cancelBooking rejects a booking that was already refunded', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [{ label: 'A1', price: 25 }]);
  const booking = sys.bookSeats(event.id, [event.seats[0].id], 'Bob');
  sys.cancelBooking(booking.id);
  assert.throws(() => sys.cancelBooking(booking.id), ConflictError);
});

test('getBooking throws NotFoundError for unknown id', () => {
  const sys = new TicketingSystem();
  assert.throws(() => sys.getBooking('nope'), NotFoundError);
});

test('listBookings returns all bookings made', () => {
  const sys = new TicketingSystem();
  const event = sys.createEvent('Show', '2030-05-01T20:00:00.000Z', [
    { label: 'A1', price: 25 },
    { label: 'A2', price: 25 },
  ]);
  sys.bookSeats(event.id, [event.seats[0].id], 'Bob');
  sys.bookSeats(event.id, [event.seats[1].id], 'Carl');
  assert.equal(sys.listBookings().length, 2);
});
