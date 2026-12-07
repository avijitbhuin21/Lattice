Add the ability to temporarily hold a seat before it is booked (e.g. while a customer is filling out payment details), so other customers cannot book it during the hold window.

1. In src/types.ts, extend `SeatStatus` to `'available' | 'booked' | 'held'`, and add an optional field `holdExpiresAt?: number` to the `Seat` interface.

2. In src/ticketing.ts add a new method:

`holdSeat(eventId: string, seatId: string, ttlMs: number, now: number = Date.now()): void`

- Throws `NotFoundError` if the event or seat does not exist (reuse existing error messages style: `Seat not found: ${seatId}`).
- Throws `ConflictError` with message `Seat already booked: ${seatId}` if the seat status is 'booked'.
- Throws `ConflictError` with message `Seat already held: ${seatId}` if the seat is currently 'held' and `seat.holdExpiresAt > now`.
- Otherwise sets `seat.status = 'held'` and `seat.holdExpiresAt = now + ttlMs`.

3. Modify `bookSeats` signature to `bookSeats(eventId: string, seatIds: string[], customerName: string, now: number = Date.now()): Booking`. When validating each seat: if the seat status is 'booked', throw `ConflictError` as before (`Seat already booked: ${seatId}`). If the seat status is 'held' and `seat.holdExpiresAt > now`, throw `ConflictError` with message `Seat is on hold: ${seatId}`. If the seat is 'held' but its hold has expired (`holdExpiresAt <= now`), treat it as bookable. On success, booked seats must have `status` set to 'booked' and `holdExpiresAt` cleared (set to `undefined`).
