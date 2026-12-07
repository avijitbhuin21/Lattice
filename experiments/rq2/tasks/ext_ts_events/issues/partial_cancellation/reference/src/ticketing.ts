import type { Event, Seat, SeatDefinition, Booking } from './types.ts';
import { NotFoundError, ValidationError, ConflictError } from './errors.ts';

export class TicketingSystem {
  private events: Map<string, Event> = new Map();
  private bookings: Map<string, Booking> = new Map();
  private eventCounter = 0;
  private seatCounter = 0;
  private bookingCounter = 0;

  createEvent(name: string, date: string, seatDefs: SeatDefinition[]): Event {
    if (!name || !name.trim()) {
      throw new ValidationError('Event name must not be empty');
    }
    if (!date || isNaN(Date.parse(date))) {
      throw new ValidationError('Event date must be a valid date string');
    }
    if (!seatDefs || seatDefs.length === 0) {
      throw new ValidationError('Event must have at least one seat');
    }
    const labels = new Set<string>();
    for (const def of seatDefs) {
      if (!def.label || !def.label.trim()) {
        throw new ValidationError('Seat label must not be empty');
      }
      if (labels.has(def.label)) {
        throw new ValidationError(`Duplicate seat label: ${def.label}`);
      }
      labels.add(def.label);
      if (def.price < 0) {
        throw new ValidationError('Seat price must not be negative');
      }
    }
    this.eventCounter += 1;
    const eventId = `evt_${this.eventCounter}`;
    const seats: Seat[] = seatDefs.map((def) => {
      this.seatCounter += 1;
      return {
        id: `seat_${this.seatCounter}`,
        label: def.label,
        price: def.price,
        status: 'available' as const,
      };
    });
    const event: Event = { id: eventId, name, date, seats };
    this.events.set(eventId, event);
    return event;
  }

  getEvent(eventId: string): Event {
    const event = this.events.get(eventId);
    if (!event) {
      throw new NotFoundError(`Event not found: ${eventId}`);
    }
    return event;
  }

  listEvents(): Event[] {
    return Array.from(this.events.values());
  }

  listAvailableSeats(eventId: string): Seat[] {
    const event = this.getEvent(eventId);
    return event.seats.filter((s) => s.status === 'available');
  }

  bookSeats(eventId: string, seatIds: string[], customerName: string): Booking {
    const event = this.getEvent(eventId);
    if (!customerName || !customerName.trim()) {
      throw new ValidationError('Customer name must not be empty');
    }
    if (!seatIds || seatIds.length === 0) {
      throw new ValidationError('Must book at least one seat');
    }
    const uniqueSeatIds = new Set(seatIds);
    if (uniqueSeatIds.size !== seatIds.length) {
      throw new ValidationError('Duplicate seat ids in request');
    }
    const seatsToBook: Seat[] = [];
    for (const seatId of seatIds) {
      const seat = event.seats.find((s) => s.id === seatId);
      if (!seat) {
        throw new NotFoundError(`Seat not found: ${seatId}`);
      }
      if (seat.status !== 'available') {
        throw new ConflictError(`Seat already booked: ${seatId}`);
      }
      seatsToBook.push(seat);
    }
    for (const seat of seatsToBook) {
      seat.status = 'booked';
    }
    const totalPrice = seatsToBook.reduce((sum, s) => sum + s.price, 0);
    this.bookingCounter += 1;
    const booking: Booking = {
      id: `bkg_${this.bookingCounter}`,
      eventId,
      seatIds: seatsToBook.map((s) => s.id),
      customerName,
      totalPrice,
      status: 'confirmed',
      createdAt: new Date().toISOString(),
    };
    this.bookings.set(booking.id, booking);
    return booking;
  }

  getBooking(bookingId: string): Booking {
    const booking = this.bookings.get(bookingId);
    if (!booking) {
      throw new NotFoundError(`Booking not found: ${bookingId}`);
    }
    return booking;
  }

  listBookings(): Booking[] {
    return Array.from(this.bookings.values());
  }

  cancelBooking(bookingId: string): Booking {
    const booking = this.getBooking(bookingId);
    if (booking.status === 'refunded') {
      throw new ConflictError(`Booking already refunded: ${bookingId}`);
    }
    const event = this.getEvent(booking.eventId);
    for (const seatId of booking.seatIds) {
      const seat = event.seats.find((s) => s.id === seatId);
      if (seat) {
        seat.status = 'available';
      }
    }
    booking.status = 'refunded';
    return booking;
  }

  cancelSeats(bookingId: string, seatIds: string[]): Booking {
    const booking = this.getBooking(bookingId);
    if (booking.status === 'refunded') {
      throw new ConflictError(`Booking already refunded: ${bookingId}`);
    }
    if (!seatIds || seatIds.length === 0) {
      throw new ValidationError('Must cancel at least one seat');
    }
    for (const seatId of seatIds) {
      if (!booking.seatIds.includes(seatId)) {
        throw new ValidationError(`Seat ${seatId} is not part of booking ${bookingId}`);
      }
    }
    const event = this.getEvent(booking.eventId);
    for (const seatId of seatIds) {
      const seat = event.seats.find((s) => s.id === seatId);
      if (seat) {
        seat.status = 'available';
        booking.totalPrice -= seat.price;
      }
      booking.seatIds = booking.seatIds.filter((id) => id !== seatId);
    }
    if (booking.seatIds.length === 0) {
      booking.status = 'refunded';
    }
    return booking;
  }
}
