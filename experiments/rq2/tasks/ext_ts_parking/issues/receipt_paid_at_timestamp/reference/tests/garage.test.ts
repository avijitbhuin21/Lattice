import test from 'node:test';
import assert from 'node:assert/strict';
import { Garage, occupancyReport } from '../src/garage.ts';
import { calculateFeeCents } from '../src/rates.ts';
import { PaymentProcessor, formatReceipt } from '../src/payments.ts';

const HOUR = 3600000;
const MINUTE = 60000;

function makeGarage(): Garage {
  return new Garage([
    { id: 'A1', size: 'compact', occupied: false },
    { id: 'B1', size: 'standard', occupied: false },
    { id: 'B2', size: 'standard', occupied: false },
    { id: 'C1', size: 'oversized', occupied: false },
  ]);
}

test('parks a vehicle and marks the spot occupied', () => {
  const g = makeGarage();
  const t = g.park('ABC-123', 'standard', 0);
  assert.equal(t.vehiclePlate, 'ABC-123');
  assert.equal(g.spots.find((s) => s.id === t.spotId)?.occupied, true);
  assert.equal(g.availableSpots().length, 3);
});

test('oversized vehicle only fits the oversized spot', () => {
  const g = makeGarage();
  const t = g.park('BIG-1', 'oversized', 0);
  assert.equal(t.spotId, 'C1');
});

test('throws NoAvailableSpot when nothing fits', () => {
  const g = new Garage([{ id: 'A1', size: 'compact', occupied: false }]);
  g.park('CAR-1', 'compact', 0);
  assert.throws(() => g.park('CAR-2', 'standard', 0), /NoAvailableSpot/);
});

test('exit sets exitAt, frees the spot and rejects double exit', () => {
  const g = makeGarage();
  const t = g.park('ABC-123', 'standard', 0);
  g.exit(t.id, HOUR);
  assert.equal(t.exitAt, HOUR);
  assert.equal(g.spots.find((s) => s.id === t.spotId)?.occupied, false);
  assert.throws(() => g.exit(t.id, 2 * HOUR), /AlreadyExited/);
  assert.throws(() => g.exit('T-99', HOUR), /UnknownTicket/);
});

test('grace period is free', () => {
  assert.equal(calculateFeeCents(0, 15 * MINUTE), 0);
});

test('partial hours round up', () => {
  assert.equal(calculateFeeCents(0, HOUR + 1), 1000);
});

test('daily max caps long stays', () => {
  assert.equal(calculateFeeCents(0, 10 * HOUR), 4000);
});

test('pay ticket produces a receipt', () => {
  const g = makeGarage();
  const p = new PaymentProcessor();
  const t = g.park('XYZ-9', 'standard', 0);
  g.exit(t.id, 2 * HOUR);
  const r = p.payTicket(t, 2 * HOUR);
  assert.equal(r.amountCents, 1000);
  assert.equal(t.paid, true);
  assert.equal(p.receipts.length, 1);
  assert.throws(() => p.payTicket(t, 2 * HOUR), /AlreadyPaid/);
});

test('rejects payment before exit and underpayment', () => {
  const g = makeGarage();
  const p = new PaymentProcessor();
  const t = g.park('XYZ-9', 'standard', 0);
  assert.throws(() => p.payTicket(t, 0), /NotExited/);
  g.exit(t.id, 2 * HOUR);
  assert.throws(() => p.payTicket(t, 2 * HOUR, 500), /InsufficientPayment/);
});

test('occupancy report counts occupied spots', () => {
  const g = makeGarage();
  assert.equal(occupancyReport(g), '0/4 spots occupied');
  g.park('A-1', 'compact', 0);
  assert.equal(occupancyReport(g), '1/4 spots occupied');
});

test('formatReceipt renders dollars and paid-at time', () => {
  assert.equal(
    formatReceipt({ ticketId: 'T-9', amountCents: 1250, paidAt: 0 }),
    'Receipt T-9: $12.50 (paid 1970-01-01T00:00:00.000Z)',
  );
});
