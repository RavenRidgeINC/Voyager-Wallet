import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { runBalances } from './balances.mjs';

const ADDRESS = '0xAB0123456789abcdef0123456789abcdef012345';
const BLOCK = '0x20000000000001';
const ERC20_BALANCE = '0x' + (123456789012345678901234n).toString(16).padStart(64, '0');
const NATIVE_BALANCE = '0x' + (123456789012345678901234567890123456789n).toString(16);

function rpcResponse(request, result) {
  return { ok: true, json: async () => ({ jsonrpc: '2.0', id: request.id, result }) };
}

async function invoke(args, reply) {
  const calls = [];
  const output = [];
  const errors = [];

  const status = await runBalances(args, {
    fetcher: async (url, options) => {
      const request = JSON.parse(options.body);
      calls.push({ url, options, request });
      return reply(request);
    },
    write: (line) => output.push(line),
    writeError: (line) => errors.push(line),
  });

  return { status, calls, output, errors };
}

test('the CLI prints offline usage and identifies both providers', async () => {
  const cli = fileURLToPath(new URL('./balances.mjs', import.meta.url));
  const result = spawnSync(process.execPath, [cli], { encoding: 'utf8', timeout: 5000 });
  assert.equal(result.status, 0);
  assert.equal(result.stderr, '');
  assert.match(result.stdout, /public address/);
  assert.match(result.stdout, /PublicNode/);
  assert.match(result.stdout, /https:\/\/ethereum-rpc\.publicnode\.com/);
  assert.match(result.stdout, /https:\/\/mainnet\.base\.org/);

  const help = await invoke(['--help']);
  assert.equal(help.status, 0);
  assert.deepEqual(help.calls, []);
});

for (const [key, name, url, chainId, usdc] of [
  ['ethereum', 'Ethereum', 'https://ethereum-rpc.publicnode.com', '0x1', '0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48'],
  ['base', 'Base', 'https://mainnet.base.org', '0x2105', '0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913'],
]) {
  test(`${name} reads precise balances at one explicit block`, async () => {
    const values = {
      eth_chainId: chainId,
      eth_blockNumber: BLOCK,
      eth_getBalance: NATIVE_BALANCE,
      eth_call: ERC20_BALANCE,
    };
    const result = await invoke([key, ADDRESS], (request) => rpcResponse(request, values[request.method]));

    assert.equal(result.status, 0);
    assert.deepEqual(result.errors, []);
    assert.equal(result.output.length, 1);
    assert.ok(!result.output[0].includes(ADDRESS));
    assert.deepEqual(JSON.parse(result.output[0]), {
      network: name,
      block: '9007199254740993',
      ETH: '123456789012345678901.234567890123456789',
      USDC: '123456789012345678.901234',
    });

    assert.deepEqual(
      result.calls.map(({ request }) => [request.id, request.method, request.params]),
      [
        [1, 'eth_chainId', []],
        [2, 'eth_blockNumber', []],
        [3, 'eth_getBalance', [ADDRESS, BLOCK]],
        [4, 'eth_call', [{
          to: usdc,
          data: '0x70a08231000000000000000000000000ab0123456789abcdef0123456789abcdef012345',
        }, BLOCK]],
      ],
    );
    for (const call of result.calls) {
      assert.equal(call.url, url);
      assert.equal(call.options.method, 'POST');
      assert.equal(call.options.redirect, 'error');
      assert.equal(call.options.cache, 'no-store');
      assert.ok(call.options.signal instanceof AbortSignal);
    }
  });
}

test('invalid network, address and argument count fail before any request', async () => {
  for (const args of [
    ['sepolia', ADDRESS],
    ['constructor', ADDRESS],
    ['ethereum', ADDRESS.slice(0, -1)],
    ['ethereum', ADDRESS + '\n'],
    ['ethereum', ADDRESS.replace('AB', 'GZ')],
    ['ethereum', ADDRESS, '--help'],
    ['ethereum'],
  ]) {
    const result = await invoke(args);
    assert.equal(result.status, 1);
    assert.deepEqual(result.calls, []);
    assert.deepEqual(result.output, []);
    assert.equal(result.errors.length, 1);
    assert.ok(!result.errors[0].includes(ADDRESS));
  }
});

test('invalid chain or block responses stop before address disclosure', async () => {
  const cases = [
    ['eth_chainId', (request) => rpcResponse(request, '0x2105'), ['eth_chainId']],
    ['eth_chainId', (request) => rpcResponse(request, '0x01'), ['eth_chainId']],
    ['eth_chainId', () => ({ ok: true, json: async () => ({ jsonrpc: '2.0', id: 2, result: '0x1' }) }), ['eth_chainId']],
    ['eth_chainId', () => ({ ok: true, json: async () => ({ jsonrpc: '2.0', id: 1 }) }), ['eth_chainId']],
    ['eth_blockNumber', (request) => rpcResponse(request, 'latest'), ['eth_chainId', 'eth_blockNumber']],
    ['eth_blockNumber', (request) => rpcResponse(request, null), ['eth_chainId', 'eth_blockNumber']],
  ];
  for (const [failedMethod, fail, expectedMethods] of cases) {
    const result = await invoke(['ethereum', ADDRESS], (request) => (
      request.method === failedMethod ? fail(request) : rpcResponse(request, '0x1')
    ));
    assert.equal(result.status, 1);
    assert.deepEqual(result.output, []);
    assert.deepEqual(result.calls.map(({ request }) => request.method), expectedMethods);
    assert.ok(result.calls.every(({ options }) => !options.body.includes(ADDRESS)));
  }
});

test('rejects malformed balances and sanitizes failures', async () => {
  const failedValues = [
    ['eth_getBalance', (request) => rpcResponse(request, '0x00')],
    ['eth_getBalance', (request) => rpcResponse(request, 0)],
    ['eth_call', (request) => rpcResponse(request, '0x0')],
    ['eth_call', (request) => rpcResponse(request, '0x' + '00'.repeat(64))],
    ['eth_call', (request) => ({
      ok: true,
      json: async () => ({ jsonrpc: '2.0', id: request.id, error: { message: ADDRESS } }),
    })],
    ['eth_call', () => ({ ok: false, status: 302 })],
    ['eth_call', () => ({ ok: true, json: async () => { throw new SyntaxError(ADDRESS); } })],
    ['eth_call', () => { throw new Error(ADDRESS); }],
  ];
  const values = {
    eth_chainId: '0x1',
    eth_blockNumber: BLOCK,
    eth_getBalance: '0x0',
    eth_call: ERC20_BALANCE,
  };

  for (const [failedMethod, fail] of failedValues) {
    const result = await invoke(['ethereum', ADDRESS], (request) => (
      request.method === failedMethod ? fail(request) : rpcResponse(request, values[request.method])
    ));
    assert.equal(result.status, 1);
    assert.deepEqual(result.output, []);
    assert.deepEqual(result.errors, ['Could not read balances from the RPC provider.']);
  }
});

test('reports zero and one base unit without rounding', async () => {
  const values = {
    eth_chainId: '0x2105',
    eth_blockNumber: '0x1',
    eth_getBalance: '0x0',
    eth_call: '0x' + '1'.padStart(64, '0'),
  };
  const result = await invoke(['base', ADDRESS], (request) => rpcResponse(request, values[request.method]));
  assert.equal(result.status, 0);
  assert.deepEqual(JSON.parse(result.output[0]), { network: 'Base', block: '1', ETH: '0', USDC: '0.000001' });
});
