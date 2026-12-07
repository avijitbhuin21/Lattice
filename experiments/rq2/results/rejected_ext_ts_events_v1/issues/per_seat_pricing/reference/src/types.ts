export type SeatStatus = 'available' | 'booked';

export type Seat = {
  id: string;
  status: SeatStatus;
  price: number;
};

export type EventRecord = {
  id: string;
  name: string;
  price: number;
  seats: Map<string, Seat>;
};

export type BookingStatus = 'confirmed' | 'cancelled';

export type Booking = {
  id: string;
  eventId: string;
  seatIds: string[];
  customer: string;
  status: BookingStatus;
  totalPrice: number;
  createdAt: number;
};

export type Refund = {
  bookingId: string;
  amount: number;
  processedAt: number;
};
