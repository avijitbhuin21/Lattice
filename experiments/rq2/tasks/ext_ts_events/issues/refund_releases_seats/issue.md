Bug report: after refundBooking the refunded seats stay 'booked' forever, so they can never be sold again.

Fix refundBooking in src/refunds.ts so that it sets every seat of the refunded booking back to 'available' (only seats whose status is 'booked' should be touched). The booking status change, the error behavior and the returned Refund must stay exactly as they are.
