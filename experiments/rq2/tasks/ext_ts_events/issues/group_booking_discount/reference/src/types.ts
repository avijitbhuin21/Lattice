// src/types.ts
// Shared domain types for the ticketing service.

export type SeatStatus = 'available' | 'booked';

export interface Seat {
  id: string; // e.g. 'A1' (row letter + seat number)
  row: string; // e.g. 'A'
  number: number; // e.g. 1
  status: SeatStatus;
  priceCents: number;
}

export interface TicketedEvent {
  id: string;
  name: string;
  // ISO 8601 start time of the event, e.g. '2030-06-01T19:00:00.000Z'
  date: string;
  seats: Seat[];
}

export type BookingStatus = 'confirmed' | 'cancelled' | 'refunded';

export interface Booking {
  id: string; // 'B1', 'B2', ...
  eventId: string;
  seatIds: string[];
  customerEmail: string;
  status: BookingStatus;
  totalCents: number;
  // Discount applied to group bookings of 4+ seats; 0 when there is none.
  discountCents: number;
  // ISO 8601 timestamp of when the booking was created
  createdAt: string;
}

export interface Refund {
  id: string; // 'R1', 'R2', ...
  bookingId: string;
  amountCents: number;
  reason: string;
  // ISO 8601 timestamp of when the refund was issued
  refundedAt: string;
}
