import test from 'node:test';
import assert from 'node:assert/strict';
import { Garage } from '../src/garage.ts';
import { PaymentProcessor } from '../src/payments.ts';

const HOUR = 3600000;

test('overpayment returns change', () => {
  const g = new Garage([{ id: 'B1', size: 'standard', occupied: false }]);
  const p = new PaymentProcessor();
  const t = g.park('CH-1', 'standard', 0);
  g.exit(t.id, 2 * HOUR);
  const r = p.payTicket(t, 2 * HOUR, 2000);
  assert.equal(r.amountCents, 2000);
  assert.equal(r.changeCents, 1000);
});

test('exact payment has zero change', () => {
  const g = new Garage([{ id: 'B1', size: 'standard', occupied: false }]);
  const p = new PaymentProcessor();
  const t = g.park('CH-2', 'standard', 0);
  g.exit(t.id, 2 * HOUR);
  const r = p.payTicket(t, 2 * HOUR);
  assert.equal(r.amountCents, 1000);
  assert.equal(r.changeCents, 0);
});

test('underpayment is still rejected', () => {
  const g = new Garage([{ id: 'B1', size: 'standard', occupied: false }]);
  const p = new PaymentProcessor();
  const t = g.park('CH-3', 'standard', 0);
  g.exit(t.id, 2 * HOUR);
  assert.throws(() => p.payTicket(t, 2 * HOUR, 500), /InsufficientPayment/);
});
