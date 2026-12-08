The dashboard widget shows 'x of y seats still free' and needs a single source for those numbers.

Add to src/venue.ts an exported function 'seatSummary(event: TicketedEvent): SeatSummary', where SeatSummary is a new exported interface '{ total: number; available: number; booked: number }'. 'total' is event.seats.length; 'available' and 'booked' count the seats whose status is 'available' and 'booked' respectively.
