Add a simple revenue report for the finance team.

In src/ticketing.ts add:

`getRevenueReport(): { totalRevenue: number; confirmedBookings: number; refundedBookings: number }`

- `totalRevenue` is the sum of `totalPrice` for bookings whose `status` is 'confirmed' only (refunded bookings do not count), rounded to 2 decimal places.
- `confirmedBookings` is the count of bookings with status 'confirmed'.
- `refundedBookings` is the count of bookings with status 'refunded'.
