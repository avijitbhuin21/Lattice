// src/refunds.ts
// Refunding confirmed bookings.

import type { Booking, Refund, TicketedEvent } from './types.ts';
import { findSeat } from './venue.ts';

let nextRefundNumber = 1;

export class RefundError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'RefundError';
  }
}

export function refundBooking(event: TicketedEvent, booking: Booking, reason: string): Refund {
  if (booking.status !== 'confirmed') {
    throw new RefundError(`booking ${booking.id} cannot be refunded (status: ${booking.status})`);
  }
  booking.status = 'refunded';
  for (const seatId of booking.seatIds) {
    const seat = findSeat(event, seatId);
    if (seat && seat.status === 'booked') {
      seat.status = 'available';
    }
  }
  const refund: Refund = {
    id: `R${nextRefundNumber++}`,
    bookingId: booking.id,
    amountCents: booking.totalCents,
    reason,
    refundedAt: new Date().toISOString(),
  };
  return refund;
}
