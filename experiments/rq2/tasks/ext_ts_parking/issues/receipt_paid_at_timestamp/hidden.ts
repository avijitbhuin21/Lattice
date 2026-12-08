import test from 'node:test';
import assert from 'node:assert/strict';
import { formatReceipt } from '../src/payments.ts';

test('formatReceipt includes the paid-at timestamp', () => {
  const r = { ticketId: 'T-9', amountCents: 1250, paidAt: 2 * 3600000 };
  assert.equal(formatReceipt(r), 'Receipt T-9: $12.50 (paid 1970-01-01T02:00:00.000Z)');
});
