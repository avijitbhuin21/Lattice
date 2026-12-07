Add partial booking cancellation. Customers who booked multiple seats in one booking should be able to cancel just some of the seats instead of the whole booking.

Add a new method to `TicketingSystem` in src/ticketing.ts:

`cancelSeats(bookingId: string, seatIds: string[]): Booking`

Behavior:
- Throws `NotFoundError` (from src/errors.ts) if the booking does not exist, message `Booking not found: ${bookingId}` (reuse getBooking).
- Throws `ConflictError` with message `Booking already refunded: ${bookingId}` if the booking's status is already 'refunded'.
- Throws `ValidationError` with message 'Must cancel at least one seat' if `seatIds` is empty.
- Throws `ValidationError` with message `Seat ${seatId} is not part of booking ${bookingId}` if any requested seatId is not currently in the booking's seatIds.
- For every seat id being cancelled: mark the corresponding seat in the event back to status 'available', subtract its price from `booking.totalPrice`, and remove it from `booking.seatIds`.
- If, after removal, `booking.seatIds` is empty, set `booking.status` to 'refunded'. Otherwise the booking stays 'confirmed'.
- Returns the mutated booking object.
