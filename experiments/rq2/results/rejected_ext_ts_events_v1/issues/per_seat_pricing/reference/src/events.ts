import type { EventRecord, Seat } from './types.ts';

export class EventStore {
  private events = new Map<string, EventRecord>();

  createEvent(
    id: string,
    name: string,
    price: number,
    seatIds: string[],
    seatPrices?: Record<string, number>
  ): EventRecord {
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
      const seatPrice = seatPrices && seatPrices[seatId] !== undefined ? seatPrices[seatId] : price;
      seats.set(seatId, { id: seatId, status: 'available', price: seatPrice });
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
}
