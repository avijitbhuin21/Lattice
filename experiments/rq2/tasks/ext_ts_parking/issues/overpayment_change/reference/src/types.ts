export type SpotSize = 'compact' | 'standard' | 'oversized';

export interface Spot {
  id: string;
  size: SpotSize;
  occupied: boolean;
}

export interface Ticket {
  id: string;
  spotId: string;
  vehiclePlate: string;
  entryAt: number; // epoch ms
  exitAt: number | null; // epoch ms, null while the car is parked
  paid: boolean;
}

export interface Receipt {
  ticketId: string;
  amountCents: number;
  changeCents: number;
  paidAt: number; // epoch ms
}
