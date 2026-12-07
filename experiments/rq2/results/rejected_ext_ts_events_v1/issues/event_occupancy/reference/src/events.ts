import type { EventRecord, Seat } from './types.ts';

export class EventStore {
  private events = new Map<string, EventRecord>();

  createEvent(id: string, name: string, price: number, seatIds: string[]): EventRecord {
    if (this.events.has(id)) {
      throw new Error(`Event already exists: ${id}`);
    }
    if (price < 0) {
      throw new Error('Price must be non-negative');
    }
    if (seatIds.length === 0) {
      throw new Error('Event must have at least one seat');
    }
    const seats = new Map<string, Seat>();
    for (const seatId of seatIds) {
      if (seats.has(seatId)) {
        throw new Error(`Duplicate seat id: ${seatId}`);
      }
      seats.set(seatId, { id: seatId, status: 'available' });
    }
    const event: EventRecord = { id, name, price, seats };
    this.events.set(id, event);
    return event;
  }

  getEvent(id: string): EventRecord {
    const event = this.events.get(id);
    if (!event) {
      throw new Error(`Event not found: ${id}`);
    }
    return event;
  }

  listEvents(): EventRecord[] {
    return [...this.events.values()];
  }

  getSeat(eventId: string, seatId: string): Seat {
    const event = this.getEvent(eventId);
    const seat = event.seats.get(seatId);
    if (!seat) {
      throw new Error(`Seat not found: ${seatId}`);
    }
    return seat;
  }

  getAvailableSeats(eventId: string): string[] {
    const event = this.getEvent(eventId);
    return [...event.seats.values()]
      .filter((s) => s.status === 'available')
      .map((s) => s.id)
      .sort();
  }

  getEventOccupancy(eventId: string): {
    eventId: string;
    totalSeats: number;
    bookedSeats: number;
    availableSeats: number;
    occupancyRate: number;
  } {
    const event = this.getEvent(eventId);
    const seats = [...event.seats.values()];
    const totalSeats = seats.length;
    const bookedSeats = seats.filter((s) => s.status === 'booked').length;
    const availableSeats = totalSeats - bookedSeats;
    const occupancyRate = totalSeats === 0 ? 0 : Math.round((bookedSeats / totalSeats) * 10000) / 100;
    return { eventId, totalSeats, bookedSeats, availableSeats, occupancyRate };
  }
}
