Support a customer self-service page: given a customer's name, list their bookings.

In src/ticketing.ts add:

`getBookingsByCustomer(customerName: string): Booking[]`

- Matches bookings whose `customerName`, trimmed and lower-cased, equals the given `customerName`, trimmed and lower-cased (case-insensitive exact match, not substring).
- Returns matches sorted ascending by `createdAt`.
- Returns an empty array if there are no matches.
