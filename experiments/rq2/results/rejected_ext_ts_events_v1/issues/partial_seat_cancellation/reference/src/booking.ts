import type { Booking, Refund } from './types.ts';
import { EventStore } from './events.ts';

export class BookingService {
  private bookings = new Map<string, Booking>();
  private nextId = 1;

  constructor(private eventStore: EventStore) {}

  bookSeats(eventId: string, seatIds: string[], customer: string): Booking {
    const event = this.eventStore.getEvent(eventId);
    if (seatIds.length === 0) {
      throw new Error('Must book at least one seat');
    }
    const seen = new Set<string>();
    for (const seatId of seatIds) {
      if (seen.has(seatId)) {
        throw new Error(`Duplicate seat in request: ${seatId}`);
      }
      seen.add(seatId);
    }
    for (const seatId of seatIds) {
      const seat = this.eventStore.getSeat(eventId, seatId);
      if (seat.status !== 'available') {
        throw new Error(`Seat already booked: ${seatId}`);
      }
    }
    for (const seatId of seatIds) {
      const seat = this.eventStore.getSeat(eventId, seatId);
      seat.status = 'booked';
    }
    const booking: Booking = {
      id: `B${this.nextId++}`,
      eventId,
      seatIds: [...seatIds],
      customer,
      status: 'confirmed',
      totalPrice: event.price * seatIds.length,
      createdAt: Date.now(),
    };
    this.bookings.set(booking.id, booking);
    return booking;
  }

  getBooking(id: string): Booking {
    const booking = this.bookings.get(id);
    if (!booking) {
      throw new Error(`Booking not found: ${id}`);
    }
    return booking;
  }

  listBookingsForEvent(eventId: string): Booking[] {
    return [...this.bookings.values()].filter((b) => b.eventId === eventId);
  }

  cancelBooking(bookingId: string): Refund {
    const booking = this.getBooking(bookingId);
    if (booking.status === 'cancelled') {
      throw new Error(`Booking already cancelled: ${bookingId}`);
    }
    for (const seatId of booking.seatIds) {
      const seat = this.eventStore.getSeat(booking.eventId, seatId);
      seat.status = 'available';
    }
    booking.status = 'cancelled';
    const refund: Refund = {
      bookingId,
      amount: booking.totalPrice,
      processedAt: Date.now(),
    };
    return refund;
  }

  cancelSeats(bookingId: string, seatIds: string[]): Refund {
    const booking = this.getBooking(bookingId);
    if (booking.status === 'cancelled') {
      throw new Error(`Booking already cancelled: ${bookingId}`);
    }
    if (seatIds.length === 0) {
      throw new Error('No seats specified');
    }
    for (const seatId of seatIds) {
      if (!booking.seatIds.includes(seatId)) {
        throw new Error(`Seat not in booking: ${seatId}`);
      }
    }
    const pricePerSeat = booking.totalPrice / booking.seatIds.length;
    const refundAmount = pricePerSeat * seatIds.length;
    for (const seatId of seatIds) {
      const seat = this.eventStore.getSeat(booking.eventId, seatId);
      seat.status = 'available';
    }
    booking.seatIds = booking.seatIds.filter((id) => !seatIds.includes(id));
    booking.totalPrice -= refundAmount;
    if (booking.seatIds.length === 0) {
      booking.status = 'cancelled';
    }
    const refund: Refund = {
      bookingId,
      amount: refundAmount,
      processedAt: Date.now(),
    };
    return refund;
  }
}
