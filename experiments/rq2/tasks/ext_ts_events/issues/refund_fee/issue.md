Finance: we can no longer refund 100% of the order.

refundBooking in src/refunds.ts must return 'amountCents = Math.floor(booking.totalCents * 0.9)' and also record 'feeCents = booking.totalCents - amountCents'. Add a required numeric field 'feeCents' to the Refund interface in src/types.ts. Note: tests/refunds.test.ts currently asserts a full refund; update it so the visible suite keeps passing.
