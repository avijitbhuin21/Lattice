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

export function refundBooking(event: TicketedEvent, booking: Booking, reason: string): Refund {
  if (booking.status !== 'confirmed') {
    throw new RefundError(`booking ${booking.id} cannot be refunded (status: ${booking.status})`);
  }
  booking.status = 'refunded';
  const refund: Refund = {
    id: `R${nextRefundNumber++}`,
    bookingId: booking.id,
    amountCents: booking.totalCents,
    reason,
    refundedAt: new Date().toISOString(),
  };
  return refund;
}
