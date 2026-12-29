import assert from 'node:assert/strict';
import test from 'node:test';
import { readPublic } from './public-chains.mjs';

const BTC_ADDRESSES = [
  '1111111111111111111114oLvT2',
  '31h1vYVSYuKP6AhS86fbRdMw9XHieotbST',
  'bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4',
  'BC1PQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQPQQENM',
];
const SOL_ADDRESS = '11111111111111111111111111111111';
const NEAR_ACCOUNT = 'example.test-wallet.near';

test('Bitcoin reads confirmed sums for mainnet legacy and SegWit addresses', async () => {
  for (const address of BTC_ADDRESSES) {
    const canonical = address.startsWith('BC1') ? address.toLowerCase() : address;
    let requests = 0;
    const result = await readPublic('bitcoin', address, async (url, options) => {
      requests += 1;
      assert.equal(url, `https://blockstream.info/api/address/${canonical}`);
      assert.equal(options.method, 'GET');
      assert.equal(options.redirect, 'error');
      assert.equal(options.cache, 'no-store');
      assert.ok(options.signal instanceof AbortSignal);
      return new Response(`{
        "address":"${canonical}",
        "chain_stats":{"funded_txo_sum":9007199254740993,"spent_txo_sum":9007199254740992},
        "mempool_stats":{"funded_txo_sum":987654321,"spent_txo_sum":0}
      }`);
    });
    assert.equal(requests, 1);
    assert.deepEqual(result, {
      height: 'Terkonfirmasi',
      balances: [{ symbol: 'BTC', amount: '0.00000001' }],
    });
  }
});

test('Solana requests a finalized SOL balance and keeps u64 precision', async () => {
  const result = await readPublic('solana', SOL_ADDRESS, async (url, options) => {
    assert.equal(url, 'https://api.mainnet-beta.solana.com');
    assert.equal(options.method, 'POST');
    assert.equal(options.headers['content-type'], 'application/json');
    assert.equal(options.redirect, 'error');
    assert.ok(options.signal instanceof AbortSignal);
    assert.deepEqual(JSON.parse(options.body), {
      jsonrpc: '2.0',
      id: 1,
      method: 'getBalance',
      params: [SOL_ADDRESS, { commitment: 'finalized' }],
    });
    return new Response(`{
      "jsonrpc":"2.0","id":1,
      "result":{"context":{"slot":9007199254740993},"value":18446744073709551615}
    }`);
  });
  assert.deepEqual(result, {
    height: 'Slot 9007199254740993',
    balances: [{ symbol: 'SOL', amount: '18446744073.709551615' }],
  });
});

test('NEAR requests a final view_account and reports a nonzero locked balance', async () => {
  const result = await readPublic('near', NEAR_ACCOUNT, async (url, options) => {
    assert.equal(url, 'https://rpc.mainnet.fastnear.com');
    assert.equal(options.method, 'POST');
    assert.equal(options.headers['content-type'], 'application/json');
    assert.equal(options.redirect, 'error');
    assert.ok(options.signal instanceof AbortSignal);
    assert.deepEqual(JSON.parse(options.body), {
      jsonrpc: '2.0',
      id: 1,
      method: 'query',
      params: { request_type: 'view_account', finality: 'final', account_id: NEAR_ACCOUNT },
    });
    return new Response(`{
      "jsonrpc":"2.0","id":1,
      "result":{"block_height":9007199254740993,"amount":"1234567890123456789012345",
      "locked":"100000000000000000000000"}
    }`);
  });
  assert.deepEqual(result, {
    height: 'Blok 9007199254740993',
    balances: [{ symbol: 'NEAR', amount: '1.234567890123456789012345' },
      { symbol: 'NEAR terkunci', amount: '0.1' }],
  });
});

test('NEAR omits the locked row when the reported locked balance is zero', async () => {
  const result = await readPublic('near', NEAR_ACCOUNT, async () => new Response(`{
    "jsonrpc":"2.0","id":1,"result":{"block_height":25,"amount":"0","locked":"0"}
  }`));
  assert.deepEqual(result, { height: 'Blok 25', balances: [{ symbol: 'NEAR', amount: '0' }] });
});

test('invalid or ambiguous inputs never reach the providers', async () => {
  let requests = 0;
  const fetcher = () => { requests += 1; };
  const invalid = {
    bitcoin: [null, '1111111111111111111114oLvT3', 'tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx',
      'BC1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4', 'bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5',
      `K${'1'.repeat(51)}`, `${BTC_ADDRESSES[0]}/extra`, `${BTC_ADDRESSES[0]}\n`],
    solana: [SOL_ADDRESS.slice(1), '1'.repeat(33), 'z'.repeat(44), `0${SOL_ADDRESS.slice(1)}`,
      `ed25519:${SOL_ADDRESS}`, '1'.repeat(64), '[1,2,3]', `${SOL_ADDRESS} `],
    near: ['a', 'Example.near', 'example..near', '-example.near', 'example.near\n',
      `ed25519:${SOL_ADDRESS}`, 'a'.repeat(64), `0x${'a'.repeat(40)}`, 'word another word'],
  };
  for (const [chain, addresses] of Object.entries(invalid)) {
    for (const address of addresses) {
      await assert.rejects(readPublic(chain, address, fetcher), { name: 'TypeError', message: 'Invalid address' });
    }
  }
  assert.equal(requests, 0);
});

test('Bitcoin rejects a different address, malformed stats and overspending', async () => {
  const address = BTC_ADDRESSES[0];
  for (const message of [
    `{"address":"${BTC_ADDRESSES[1]}","chain_stats":{"funded_txo_sum":5,"spent_txo_sum":0}}`,
    `{"address":"${address}","chain_stats":{"funded_txo_sum":0,"spent_txo_sum":1}}`,
    `{"address":"${address}","chain_stats":{"funded_txo_sum":"5","spent_txo_sum":0}}`,
    `{"address":"${address}","mempool_stats":{"funded_txo_sum":5,"spent_txo_sum":0}}`,
  ]) {
    await assert.rejects(readPublic('bitcoin', address, async () => new Response(message)), /Unable to read public balance/);
  }
});

test('JSON-RPC rejects malformed envelopes and invalid unsigned fields', async () => {
  for (const message of [
    '{"jsonrpc":"2.0","id":"1","result":{"context":{"slot":1},"value":0}}',
    '{"jsonrpc":"2.0","id":1,"error":null,"result":{"context":{"slot":1},"value":0}}',
    '{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":1},"value":18446744073709551616}}',
    '{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":-1},"value":0}}',
    '{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":1},"value":0.5}}',
    '{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":1},"value":1e3}}',
    '{"jsonrpc":"2.0","id":1,"result":{"value":1}}',
  ]) {
    await assert.rejects(readPublic('solana', SOL_ADDRESS, async () => new Response(message)), /Unable to read public balance/);
  }
  for (const message of [
    '{"jsonrpc":"2.0","id":1,"result":{"block_height":25,"amount":"-1","locked":"0"}}',
    '{"jsonrpc":"2.0","id":1,"result":{"block_height":25,"amount":"0"}}',
    '{"jsonrpc":"2.0","id":1,"result":{"block_height":25,"amount":"340282366920938463463374607431768211456","locked":"0"}}',
  ]) {
    await assert.rejects(readPublic('near', NEAR_ACCOUNT, async () => new Response(message)), /Unable to read public balance/);
  }
});

test('public reader errors never expose response bodies or fetch exception messages', async () => {
  for (const fetcher of [
    async () => new Response('untrusted text', { status: 429 }),
    async () => new Response('untrusted text'),
    async () => Response.redirect('https://example.test'),
    async () => { throw new Error('untrusted text'); },
  ]) {
    await assert.rejects(readPublic('near', NEAR_ACCOUNT, fetcher), {
      name: 'Error', message: 'Unable to read public balance',
    });
  }
});
