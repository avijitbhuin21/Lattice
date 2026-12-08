export type SpotType = 'compact' | 'large';

export type Spot = {
  id: string;
  type: SpotType;
  occupied: boolean;
};

export type TicketStatus = 'open' | 'paid';

export type Ticket = {
  id: string;
  spotId: string;
  plate: string;
  entryTime: number;
  exitTime?: number;
  amountDue?: number;
  status: TicketStatus;
};

export type PaymentMethod = 'cash' | 'card';

export type Payment = {
  ticketId: string;
  amount: number;
  paidAt: number;
  method: PaymentMethod;
};
