import { calculateFeeCents } from './rates.ts';
import type { Receipt, Ticket } from './types.ts';

export class PaymentProcessor {
  receipts: Receipt[];

  constructor() {
    this.receipts = [];
  }

  payTicket(ticket: Ticket, now: number, amountCents?: number): Receipt {
    if (ticket.exitAt === null) throw new Error('NotExited');
    if (ticket.paid) throw new Error('AlreadyPaid');
    const due = calculateFeeCents(ticket.entryAt, ticket.exitAt);
    const paid = amountCents ?? due;
    if (paid < due) throw new Error('InsufficientPayment');
    ticket.paid = true;
    const receipt: Receipt = {
      ticketId: ticket.id,
      amountCents: paid,
      changeCents: paid - due,
      paidAt: now,
    };
    this.receipts.push(receipt);
    return receipt;
  }

  totalCollectedCents(): number {
    return this.receipts.reduce((sum, r) => sum + r.amountCents, 0);
  }
}

export function formatReceipt(receipt: Receipt): string {
  return `Receipt ${receipt.ticketId}: $${(receipt.amountCents / 100).toFixed(2)}`;
}
