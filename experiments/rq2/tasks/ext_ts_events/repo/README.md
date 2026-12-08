# Event Ticketing

A tiny in-memory ticketing service: events with seat maps, seat bookings, and refunds.

Source layout:

- `src/types.ts` - shared domain types
- `src/venue.ts` - event and seat-map creation, seat lookups
- `src/booking.ts` - booking and cancellation
- `src/refunds.ts` - refunds

Run the test suite with `npm test` (requires Node 26+, no dependencies needed).
