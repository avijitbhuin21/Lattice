Sending the same seat twice in one bookSeats call (e.g. ['A1', 'B2', 'A1']) currently succeeds and charges for A1 twice while only booking it once.

Fix bookSeats in src/booking.ts: when seatIds contains the same id more than once, throw 'new BookingError(`duplicate seat ${seatId}`)' where seatId is the first id that appears a second time. The check must run before any seat is mutated, so a rejected request books nothing. Requests with distinct ids keep working exactly as before.
