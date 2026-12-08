Marketing wants a group discount: orders of four or more seats get 10% off.

In src/booking.ts, bookSeats must compute 'discountCents = Math.floor(sumOfSeatPrices / 10)' when the request books 4 or more seats, and 0 otherwise; 'totalCents' becomes sumOfSeatPrices minus the discount. Add a required numeric field 'discountCents' to the Booking interface in src/types.ts (0 when there is no discount). Bookings of 1-3 seats must be unchanged apart from the new field.
