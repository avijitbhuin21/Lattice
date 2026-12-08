export type SeatStatus = 'available' | 'booked' | 'held';

export interface Seat {
  id: string;
  label: string;
  price: number;
  status: SeatStatus;
  holdExpiresAt?: number;
}

export interface SeatDefinition {
  label: string;
  price: number;
}

export interface Event {
  id: string;
  name: string;
  date: string;
  seats: Seat[];
}

export type BookingStatus = 'confirmed' | 'refunded';

export interface Booking {
  id: string;
  eventId: string;
  seatIds: string[];
  customerName: string;
  totalPrice: number;
  status: BookingStatus;
  createdAt: string;
}
