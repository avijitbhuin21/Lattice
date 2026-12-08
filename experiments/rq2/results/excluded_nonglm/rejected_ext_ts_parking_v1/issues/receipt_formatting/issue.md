Add a new method to ParkingGarage: getReceipt(ticketId: string): string. It must only work for paid tickets. If the ticket does not exist, throw new Error(`Ticket not found: ${ticketId}`). If the ticket exists but is not paid, throw new Error(`Receipt unavailable for unpaid ticket: ${ticketId}`). For a paid ticket, return exactly this 5-line string with \n separators and no trailing newline:
Ticket: <id>
Plate: <plate>
Spot: <spotId>
DurationHours: <hours>
AmountPaid: <amount>
where <hours> is Math.max(1, Math.ceil((exitTime - entryTime)/3600000)).
