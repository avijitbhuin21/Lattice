// src/booking.ts
// Booking and cancelling seats for an event.

import type { Booking, Seat, TicketedEvent } from './types.ts';
import { findSeat } from './venue.ts';

let nextBookingNumber = 1;

// something@domain.tld with no whitespace and exactly one '@'
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

export class BookingError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'BookingError';
  }
}

export function bookSeats(event: TicketedEvent, seatIds: string[], customerEmail: string): Booking {
  if (!EMAIL_PATTERN.test(customerEmail)) {
    throw new BookingError(`invalid email ${customerEmail}`);
  }
  if (seatIds.length === 0) {
    throw new BookingError('no seats selected');
  }
  const seats: Seat[] = [];
  for (const seatId of seatIds) {
    const seat = findSeat(event, seatId);
    if (!seat) {
      throw new BookingError(`unknown seat ${seatId}`);
    }
    if (seat.status !== 'available') {
      throw new BookingError(`seat ${seatId} is not available`);
    }
    seats.push(seat);
  }
  for (const seat of seats) {
    seat.status = 'booked';
  }
  const totalCents = seats.reduce((sum, seat) => sum + seat.priceCents, 0);
  const booking: Booking = {
    id: `B${nextBookingNumber++}`,
    eventId: event.id,
    seatIds: [...seatIds],
    customerEmail,
    status: 'confirmed',
    totalCents,
    createdAt: new Date().toISOString(),
  };
  return booking;
}

export function cancelBooking(event: TicketedEvent, booking: Booking): void {
  if (booking.status !== 'confirmed') {
    throw new BookingError(`booking ${booking.id} is not confirmed`);
  }
  for (const seatId of booking.seatIds) {
    const seat = findSeat(event, seatId);
    if (seat && seat.status === 'booked') {
      seat.status = 'available';
    }
  }
  booking.status = 'cancelled';
}
