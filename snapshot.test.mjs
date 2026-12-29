import assert from 'node:assert/strict';
import test from 'node:test';
import { snapshot } from './snapshot.mjs';

test('snapshot only relays the declared fields, no address or upstream metadata', async () => {
  const sample = await snapshot(['bitcoin', 'public-fixture'], async (chain, address) => {
    assert.equal(chain, 'bitcoin');
    assert.equal(address, 'public-fixture');
    return { address, balances: [{ symbol: 'BTC', amount: '0.00000001', address }] };
  });
  assert.ok(Number.isSafeInteger(sample.observed_at));
  assert.deepEqual(sample, { version: 1, chain: 'bitcoin', observed_at: sample.observed_at,
    balances: [{ symbol: 'BTC', amount: '0.00000001' }] });
});

test('snapshot checks arguments before dispatch and propagates lookup failures', async () => {
  for (const args of [[], ['monero', 'unexpected'], ['bitcoin'], ['unknown', 'example']]) {
    await assert.rejects(snapshot(args, () => assert.fail()), /Invalid snapshot arguments/);
  }
  await assert.rejects(snapshot(['monero'], async (chain, address) => {
    assert.equal(address, '');
    throw new Error('unavailable');
  }), /unavailable/);
});
