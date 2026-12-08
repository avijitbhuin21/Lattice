// src/venue.ts
// Seat maps and event creation.

import type { Seat, TicketedEvent } from './types.ts';

export interface AvailableSeatsOptions {
  // Only seats in this row (exact match).
  row?: string;
  // Only seats costing at most this many cents.
  maxPriceCents?: number;
}

export function createEvent(
  id: string,
  name: string,
  date: string,
  rows: number,
  seatsPerRow: number,
  priceCents: number,
): TicketedEvent {
  const seats: Seat[] = [];
  for (let r = 0; r < rows; r++) {
    const row = String.fromCharCode(65 + r); // 'A', 'B', ...
    for (let n = 1; n <= seatsPerRow; n++) {
      seats.push({ id: `${row}${n}`, row, number: n, status: 'available', priceCents });
    }
  }
  return { id, name, date, seats };
}

export function findSeat(event: TicketedEvent, seatId: string): Seat | undefined {
  return event.seats.find((seat) => seat.id === seatId);
}

export function availableSeats(event: TicketedEvent, options: AvailableSeatsOptions = {}): Seat[] {
  return event.seats
    .filter((seat) => seat.status === 'available')
    .filter((seat) => options.row === undefined || seat.row === options.row)
    .filter((seat) => options.maxPriceCents === undefined || seat.priceCents <= options.maxPriceCents);
}
