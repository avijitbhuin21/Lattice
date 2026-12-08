Sales wants premium pricing for the front rows.

Change createEvent in src/venue.ts to accept an optional 7th parameter 'options: CreateEventOptions', where CreateEventOptions is a new exported interface with optional number fields 'premiumRows' and 'premiumCents'. Seats in the first 'premiumRows' rows (row 'A' is the first row) must be priced 'priceCents + premiumCents'; all other seats keep 'priceCents'. When the argument is omitted, or when 'premiumRows'/'premiumCents' are missing or 0, pricing must be exactly as before, so every existing caller keeps working unchanged.
