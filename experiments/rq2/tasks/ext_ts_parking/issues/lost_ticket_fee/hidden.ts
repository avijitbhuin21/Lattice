import test from 'node:test';
import assert from 'node:assert/strict';
import { LOST_TICKET_FEE_CENTS } from '../src/rates.ts';
import { Garage } from '../src/garage.ts';
import { PaymentProcessor } from '../src/payments.ts';

const HOUR = 3600000;

test('lost ticket flat fee', () => {
  assert.equal(LOST_TICKET_FEE_CENTS, 10000);
  const g = new Garage([{ id: 'B1', size: 'standard', occupied: false }]);
  const p = new PaymentProcessor();
  const t = g.park('LOST-1', 'standard', 0);
  g.exit(t.id, 100 * HOUR);
  const r = p.payTicket(t, 100 * HOUR, { lostTicket: true });
  assert.equal(r.amountCents, 10000);
  assert.equal(t.paid, true);
});

test('normal payment is still duration based', () => {
  const g = new Garage([{ id: 'B1', size: 'standard', occupied: false }]);
  const p = new PaymentProcessor();
  const t = g.park('OK-1', 'standard', 0);
  g.exit(t.id, 2 * HOUR);
  const r = p.payTicket(t, 2 * HOUR);
  assert.equal(r.amountCents, 1000);
});
