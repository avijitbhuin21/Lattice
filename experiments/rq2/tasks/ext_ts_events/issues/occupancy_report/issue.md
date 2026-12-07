Add a method to see how full an event is.

In src/ticketing.ts add:

`getEventOccupancy(eventId: string): { total: number; booked: number; available: number; occupancyRate: number }`

- Throws `NotFoundError` if the event does not exist (reuse `getEvent`).
- `total` is the total number of seats for the event.
- `booked` is the number of seats with status 'booked'.
- `available` is `total - booked`.
- `occupancyRate` is `booked / total`, rounded to 2 decimal places (e.g. 1 booked out of 4 seats -> 0.25).
