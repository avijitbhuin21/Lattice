// src/refunds.ts
// Refunding confirmed bookings.

import type { Booking, Refund, TicketedEvent } from './types.ts';

let nextRefundNumber = 1;

export class RefundError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'RefundError';
  }
}

// The venue keeps 10% of the ticket price as a processing fee.
export function refundBooking(event: TicketedEvent, booking: Booking, reason: string): Refund {
  if (booking.status !== 'confirmed') {
    throw new RefundError(`booking ${booking.id} cannot be refunded (status: ${booking.status})`);
  }
  booking.status = 'refunded';
  const amountCents = Math.floor(booking.totalCents * 0.9);
  const refund: Refund = {
    id: `R${nextRefundNumber++}`,
    bookingId: booking.id,
    amountCents,
    feeCents: booking.totalCents - amountCents,
    reason,
    refundedAt: new Date().toISOString(),
  };
  return refund;
}
