Limit how many seats can be booked in a single booking to prevent scalping.

In src/ticketing.ts, modify `bookSeats` so that it throws a `ValidationError` with the exact message `Cannot book more than 8 seats in a single booking` if `seatIds.length > 8`. This check should happen before any seat-existence or seat-availability checks. Booking exactly 8 seats must still succeed.
