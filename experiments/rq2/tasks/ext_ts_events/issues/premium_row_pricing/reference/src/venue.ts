// src/venue.ts
// Seat maps and event creation.

import type { Seat, TicketedEvent } from './types.ts';

export interface CreateEventOptions {
  // Number of front rows that cost extra (row 'A' is the first row).
  premiumRows?: number;
  // Extra cents added to every seat in a premium row.
  premiumCents?: number;
}

export function createEvent(
  id: string,
  name: string,
  date: string,
  rows: number,
  seatsPerRow: number,
  priceCents: number,
  options: CreateEventOptions = {},
): TicketedEvent {
  const premiumRows = options.premiumRows ?? 0;
  const premiumCents = options.premiumCents ?? 0;
  const seats: Seat[] = [];
  for (let r = 0; r < rows; r++) {
    const row = String.fromCharCode(65 + r); // 'A', 'B', ...
    const seatPriceCents = r < premiumRows ? priceCents + premiumCents : priceCents;
    for (let n = 1; n <= seatsPerRow; n++) {
      seats.push({ id: `${row}${n}`, row, number: n, status: 'available', priceCents: seatPriceCents });
    }
  }
  return { id, name, date, seats };
}

export function findSeat(event: TicketedEvent, seatId: string): Seat | undefined {
  return event.seats.find((seat) => seat.id === seatId);
}

export function availableSeats(event: TicketedEvent): Seat[] {
  return event.seats.filter((seat) => seat.status === 'available');
}
