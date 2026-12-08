The seat-map page needs server-side filtering.

Extend availableSeats in src/venue.ts to accept an optional second parameter 'options: AvailableSeatsOptions', a new exported interface with optional fields 'row' (string) and 'maxPriceCents' (number). 'row' keeps only seats whose 'row' field equals it exactly; 'maxPriceCents' keeps only seats with 'priceCents <= maxPriceCents'; when both are given, both filters apply. Booked seats are always excluded, as today. Calling availableSeats without options must behave exactly as before.
