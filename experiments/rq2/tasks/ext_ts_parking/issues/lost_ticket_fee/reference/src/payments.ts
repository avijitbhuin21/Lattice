import { calculateFeeCents, LOST_TICKET_FEE_CENTS } from './rates.ts';
import type { Receipt, Ticket } from './types.ts';

export class PaymentProcessor {
  receipts: Receipt[];

  constructor() {
    this.receipts = [];
  }

  payTicket(
    ticket: Ticket,
    now: number,
    options: { lostTicket?: boolean; amountCents?: number } = {},
  ): Receipt {
    if (ticket.exitAt === null) throw new Error('NotExited');
    if (ticket.paid) throw new Error('AlreadyPaid');
    const due = options.lostTicket
      ? LOST_TICKET_FEE_CENTS
      : calculateFeeCents(ticket.entryAt, ticket.exitAt);
    const paid = options.amountCents ?? due;
    if (paid < due) throw new Error('InsufficientPayment');
    ticket.paid = true;
    const receipt: Receipt = { ticketId: ticket.id, amountCents: paid, paidAt: now };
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
