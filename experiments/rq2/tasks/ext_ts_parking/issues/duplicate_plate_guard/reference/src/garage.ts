import type { Spot, SpotSize, Ticket } from './types.ts';

const SIZE_ORDER: SpotSize[] = ['compact', 'standard', 'oversized'];

function fits(vehicle: SpotSize, spot: SpotSize): boolean {
  return SIZE_ORDER.indexOf(vehicle) <= SIZE_ORDER.indexOf(spot);
}

export class Garage {
  spots: Spot[];
  tickets: Map<string, Ticket>;
  nextTicketId: number;

  constructor(spots: Spot[]) {
    this.spots = spots.map((s) => ({ ...s }));
    this.tickets = new Map();
    this.nextTicketId = 1;
  }

  availableSpots(): Spot[] {
    return this.spots.filter((s) => !s.occupied);
  }

  occupiedCount(): number {
    return this.spots.filter((s) => s.occupied).length;
  }

  findVehicleByPlate(plate: string): Ticket | null {
    for (const t of this.tickets.values()) {
      if (t.vehiclePlate === plate && t.exitAt === null) return t;
    }
    return null;
  }

  park(vehiclePlate: string, vehicleSize: SpotSize, now: number): Ticket {
    if (this.findVehicleByPlate(vehiclePlate)) throw new Error('DuplicateVehicle');
    const spot = this.spots.find((s) => !s.occupied && fits(vehicleSize, s.size));
    if (!spot) throw new Error('NoAvailableSpot');
    spot.occupied = true;
    const ticket: Ticket = {
      id: `T-${this.nextTicketId}`,
      spotId: spot.id,
      vehiclePlate,
      entryAt: now,
      exitAt: null,
      paid: false,
    };
    this.nextTicketId += 1;
    this.tickets.set(ticket.id, ticket);
    return ticket;
  }

  exit(ticketId: string, now: number): Ticket {
    const ticket = this.tickets.get(ticketId);
    if (!ticket) throw new Error('UnknownTicket');
    if (ticket.exitAt !== null) throw new Error('AlreadyExited');
    ticket.exitAt = now;
    const spot = this.spots.find((s) => s.id === ticket.spotId);
    if (spot) spot.occupied = false;
    return ticket;
  }

  activeTickets(): Ticket[] {
    return [...this.tickets.values()].filter((t) => t.exitAt === null);
  }
}

export function occupancyReport(garage: Garage): string {
  return `${garage.occupiedCount()}/${garage.spots.length} spots occupied`;
}
