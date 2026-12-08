import test from 'node:test';
import assert from 'node:assert/strict';
import { ParkingGarage } from '../src/garage.ts';

test('getOpenTicketByPlate returns latest open ticket copy', () => {
  const garage = new ParkingGarage([
    { id: 'C1', type: 'compact', occupied: false },
    { id: 'C2', type: 'compact', occupied: false },
    { id: 'L1', type: 'large', occupied: false },
  ]);

  const t1 = garage.parkCar('CAR-1', 'compact', 0);
  garage.exitCar(t1.id, 60 * 60 * 1000);
  garage.payTicket(t1.id, 5, 60 * 60 * 1000);

  garage.parkCar('OTHER', 'large', 0);
  const t2 = garage.parkCar('CAR-1', 'compact', 2 * 60 * 60 * 1000);

  const found = garage.getOpenTicketByPlate('CAR-1');
  assert.deepEqual(found, garage.getTicket(t2.id));
  assert.notEqual(found, garage.getTicket(t2.id));
  assert.equal(garage.getOpenTicketByPlate('MISSING'), undefined);
});
