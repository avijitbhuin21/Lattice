Refunds should apply a cancellation fee when cancelling close to the event date.

Change the signature of `cancelBooking` in src/ticketing.ts to:

`cancelBooking(bookingId: string, now: number = Date.now()): { booking: Booking; refundAmount: number }`

Behavior:
- Throws `NotFoundError` / `ConflictError` exactly as before for missing/already-refunded bookings.
- Releases the booking's seats back to 'available' as before.
- Compute hours until the event: `(Date.parse(event.date) - now) / (1000 * 60 * 60)`.
- If that is less than 24 (i.e. cancelling less than 24 hours before the event, including after the event has started), apply a 20% cancellation fee on `booking.totalPrice`; otherwise the fee is 0.
- `refundAmount` = `booking.totalPrice - fee`, rounded to 2 decimal places.
- Set `booking.status` to 'refunded' as before.
- Return `{ booking, refundAmount }` instead of just the booking.

Update any existing callers/tests in the repo that relied on `cancelBooking` returning the `Booking` directly.
