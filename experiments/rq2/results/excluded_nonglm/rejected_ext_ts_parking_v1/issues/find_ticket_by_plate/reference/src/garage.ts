import { calculateFee } from './rates.ts';
import type { Payment, Spot, SpotType, Ticket } from './models.ts';

function ticketSequence(id: string): number {
  return Number(id.slice(1));
}

export class ParkingGarage {
  private spots: Spot[];
  private tickets: Ticket[];
  private payments: Payment[];
  private nextTicketId: number;

  constructor(spots: Spot[]) {
    this.spots = spots.map((spot) => ({ ...spot }));
    this.tickets = [];
    this.payments = [];
    this.nextTicketId = 1;
  }

  listSpots(): Spot[] {
    return this.spots.map((spot) => ({ ...spot }));
  }

  parkCar(plate: string, spotType: SpotType, entryTime: number): Ticket {
    const spot = this.spots.find((item) => item.type === spotType && !item.occupied);
    if (!spot) {
      throw new Error(`No available ${spotType} spots`);
    }

    spot.occupied = true;
    const ticket: Ticket = {
      id: `T${this.nextTicketId++}`,
      spotId: spot.id,
      plate,
      entryTime,
      status: 'open',
    };
    this.tickets.push(ticket);
    return { ...ticket };
  }

  exitCar(ticketId: string, exitTime: number): Ticket {
    const ticket = this.tickets.find((item) => item.id === ticketId);
    if (!ticket) {
      throw new Error(`Ticket not found: ${ticketId}`);
    }
    if (ticket.status === 'paid') {
      throw new Error(`Ticket already paid: ${ticketId}`);
    }

    const spot = this.spots.find((item) => item.id === ticket.spotId);
    if (!spot) {
      throw new Error(`Spot not found: ${ticket.spotId}`);
    }

    const amountDue = calculateFee(spot.type, ticket.entryTime, exitTime);
    ticket.exitTime = exitTime;
    ticket.amountDue = amountDue;
    return { ...ticket };
  }

  payTicket(ticketId: string, amount: number, paidAt: number): Payment {
    const ticket = this.tickets.find((item) => item.id === ticketId);
    if (!ticket) {
      throw new Error(`Ticket not found: ${ticketId}`);
    }
    if (ticket.amountDue === undefined || ticket.exitTime === undefined) {
      throw new Error(`Ticket is not ready for payment: ${ticketId}`);
    }
    if (ticket.status === 'paid') {
      throw new Error(`Ticket already paid: ${ticketId}`);
    }
    if (amount !== ticket.amountDue) {
      throw new Error(`Incorrect payment amount: expected ${ticket.amountDue}`);
    }

    ticket.status = 'paid';
    const spot = this.spots.find((item) => item.id === ticket.spotId);
    if (spot) {
      spot.occupied = false;
    }

    const payment: Payment = { ticketId, amount, paidAt };
    this.payments.push(payment);
    return { ...payment };
  }

  getTicket(ticketId: string): Ticket | undefined {
    const ticket = this.tickets.find((item) => item.id === ticketId);
    return ticket ? { ...ticket } : undefined;
  }

  getOpenTicketByPlate(plate: string): Ticket | undefined {
    const matches = this.tickets.filter((item) => item.plate === plate && item.status === 'open');
    if (matches.length === 0) {
      return undefined;
    }
    matches.sort((a, b) => ticketSequence(b.id) - ticketSequence(a.id));
    return { ...matches[0] };
  }

  getPayments(): Payment[] {
    return this.payments.map((payment) => ({ ...payment }));
  }
}
