import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mkdtemp, writeFile, chmod, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { localDashboard } from './dashboard.mjs';
import { readMonero } from './monero.mjs';

test('fail closed before binding if the session RNG fails or returns too little data', () => {
  assert.throws(() => localDashboard({ entropy() { throw new Error('unavailable'); } }), /unavailable/);
  assert.throws(() => localDashboard({ entropy: () => Buffer.alloc(31) }), /Session unavailable/);
});

async function fixture(t, read) {
  const { server, session } = localDashboard({ read });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(() => server.close());
  const origin = 'http://127.0.0.1:' + server.address().port;
  const post = (input, headers) => fetch(origin + '/api/balances', {
    method: 'POST',
    headers: { origin, 'content-type': 'application/json', 'x-voyager': '1', 'x-voyager-session': session, ...headers },
    body: JSON.stringify(input),
  });
  return { origin, post };
}

test('offline page and live page have separate network policies, no backend files served', async t => {
  const { origin } = await fixture(t);
  for (const [path, connect] of [['/index.html', 'none'], ['/live.html', 'self']]) {
    const response = await fetch(origin + path);
    assert.equal(response.status, 200);
    assert.ok(response.headers.get('content-security-policy').includes("connect-src '" + connect + "'"));
    assert.equal(response.headers.get('cache-control'), 'no-store');
    assert.match(await response.text(), /<html lang="en">/);
  }
  assert.equal((await fetch(origin + '/dashboard.mjs')).status, 404);
});

test('local reads require this origin, session and valid input, and return only the requested snapshot', async t => {
  const calls = [];
  const data = { height: 'Slot 123', balances: [{ symbol: 'SOL', amount: '0.1' }] };
  const { post } = await fixture(t, async (...args) => { calls.push(args); return data; });
  const input = { chain: 'solana', address: '11111111111111111111111111111111' };
  for (const headers of [{ origin: 'null' }, { 'x-voyager-session': '' }, { 'x-voyager': '' }]) {
    assert.equal((await post(input, headers)).status, 403);
  }
  for (const body of [{}, null, { ...input, address: '' }, { ...input, chain: 'monero' },
    { ...input, chain: 'unknown' }, { ...input, extra: 'field' }]) {
    assert.equal((await post(body)).status, 400);
  }
  assert.deepEqual(calls, []);
  const response = await post(input);
  assert.equal(response.status, 200);
  const { at, ...snapshot } = await response.json();
  assert.ok(Number.isFinite(Date.parse(at)));
  assert.deepEqual(snapshot, data);
  assert.deepEqual(calls, [[input.chain, input.address]]);
});

test('transport failure never becomes zero or echoes upstream details', async t => {
  const { post } = await fixture(t, () => { throw new Error('provider details'); });
  const response = await post({ chain: 'monero', address: '' });
  assert.equal(response.status, 502);
  const body = await response.json();
  assert.deepEqual(Object.keys(body), ['error']);
  assert.doesNotMatch(body.error, /provider details/);
});

test('Monero uses the local login file and only requests height and all-account balances', async t => {
  const dir = await mkdtemp(join(tmpdir(), 'voyager-test-'));
  t.after(() => rm(dir, { recursive: true, force: true }));
  const path = join(dir, 'rpc.login');
  await writeFile(path, 'monero:synthetic-test-only', { mode: 0o600 });
  const calls = [];
  let balance = '{"balance":9007199254740993,"unlocked_balance":1,"multisig_import_needed":false}';
  const call = async (_, method, params) => {
    calls.push([method, params]);
    const result = method === 'get_height' ? '{"height":123}' : balance;
    return '{"jsonrpc":"2.0","id":"1","result":' + result + '}';
  };
  assert.deepEqual(await readMonero(path, call), {
    height: 'Wallet height 123 · sync not verified',
    balances: [
      { symbol: 'XMR total', amount: '9007.199254740993' },
      { symbol: 'XMR unlocked', amount: '0.000000000001' },
    ],
  });
  assert.deepEqual(calls, [['get_height', {}], ['get_balance', { all_accounts: true, strict: true }]]);
  for (balance of ['{}', '{"balance":1,"unlocked_balance":2,"multisig_import_needed":false}',
    '{"balance":1,"unlocked_balance":0,"multisig_import_needed":true}']) {
    await assert.rejects(readMonero(path, call));
  }
  await chmod(path, 0o644);
  await assert.rejects(readMonero(path, call), /login file/);
  await assert.rejects(readMonero('', call), /disabled/);
});

test('a seventh parallel read waits for a free slot via a manual retry', async t => {
  const gate = Promise.withResolvers();
  const full = Promise.withResolvers();
  let calls = 0;
  const { post } = await fixture(t, async () => {
    if (++calls === 6) full.resolve();
    await gate.promise;
    return { height: 'Slot 1', balances: [{ symbol: 'SOL', amount: '1' }] };
  });
  const input = { chain: 'solana', address: '11111111111111111111111111111111' };
  const first = Array.from({ length: 6 }, () => post(input));
  try {
    await full.promise;
    const response = await post(input);
    assert.equal(response.status, 429);
    assert.equal(calls, 6);
  } finally {
    gate.resolve();
  }
  assert.ok((await Promise.all(first)).every(response => response.status === 200));
  assert.equal((await post(input)).status, 200);
});
