Support reports bookings created under garbage addresses such as 'not-an-email'.

bookSeats in src/booking.ts must validate 'customerEmail' before it touches any seat. Treat an email as valid only if it matches /^[^\s@]+@[^\s@]+\.[^\s@]+$/ (exactly one '@', a dot in the domain, no whitespace). For an invalid email throw 'new BookingError(`invalid email ${customerEmail}`)' and leave every seat 'available'. Well-formed emails must keep booking exactly as before.
