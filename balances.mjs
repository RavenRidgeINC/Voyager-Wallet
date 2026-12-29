import { pathToFileURL } from 'node:url';

const NETWORKS = {
  ethereum: {
    name: 'Ethereum',
    url: 'https://ethereum-rpc.publicnode.com',
    chainId: 1n,
    usdc: '0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48',
  },
  base: {
    name: 'Base',
    url: 'https://mainnet.base.org',
    chainId: 8453n,
    usdc: '0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913',
  },
};

const HELP = `Read ETH and USDC balances for a public address.

Usage
  node balances.mjs <ethereum|base> <public-address>

The RPC provider receives the public address and can see your IP address.
  Ethereum (PublicNode)  ${NETWORKS.ethereum.url}
  Base                   ${NETWORKS.base.url}
Use a public EVM address with the 0x prefix followed by 40 hexadecimal digits.`;

const ADDRESS = /^0x[0-9a-fA-F]{40}$/;
const QUANTITY = /^0x(?:0|[1-9a-fA-F][0-9a-fA-F]{0,63})$/;
const ABI_UINT256 = /^0x[0-9a-fA-F]{64}$/;
const BALANCE_OF = '0x70a08231';
const TIMEOUT_MS = 10_000;

function decodeHex(value, type) {
  if (typeof value !== 'string' || !type.test(value)) {
    throw new Error('Invalid Ethereum RPC value');
  }
  return BigInt(value);
}

function formatAmount(value, decimals) {
  const digits = value.toString().padStart(decimals + 1, '0');
  const whole = digits.slice(0, -decimals);
  const fraction = digits.slice(-decimals).replace(/0+$/, '');
  return fraction ? `${whole}.${fraction}` : whole;
}

export function validEvmInput(chain, address) {
  return typeof chain === 'string' && Object.hasOwn(NETWORKS, chain)
    && typeof address === 'string' && ADDRESS.test(address);
}

export async function readBalances(chain, address, fetcher = globalThis.fetch) {
  if (!validEvmInput(chain, address)) throw new TypeError('Invalid address');
  const network = NETWORKS[chain];
  let requestId = 0;

  async function rpc(method, params) {
    const id = ++requestId;
    const response = await fetcher(network.url, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ jsonrpc: '2.0', id, method, params }),
      redirect: 'error',
      cache: 'no-store',
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
    if (!response.ok) {
      throw new Error('Invalid Ethereum RPC HTTP response');
    }

    const message = await response.json();
    if (
      !message || typeof message !== 'object' || Array.isArray(message)
      || message.jsonrpc !== '2.0' || message.id !== id
      || Object.hasOwn(message, 'error') || !Object.hasOwn(message, 'result')
    ) {
      throw new Error('Invalid Ethereum RPC response');
    }
    return message.result;
  }

  const chainId = decodeHex(await rpc('eth_chainId', []), QUANTITY);
  if (chainId !== network.chainId) {
    throw new Error('Unexpected Ethereum RPC chain');
  }

  const blockTag = await rpc('eth_blockNumber', []);
  const block = decodeHex(blockTag, QUANTITY);
  const data = BALANCE_OF + address.slice(2).toLowerCase().padStart(64, '0');
  const [nativeBalance, tokenBalance] = await Promise.all([
    rpc('eth_getBalance', [address, blockTag]),
    rpc('eth_call', [{ to: network.usdc, data }, blockTag]),
  ]);

  return {
    network: network.name,
    block: block.toString(),
    ETH: formatAmount(decodeHex(nativeBalance, QUANTITY), 18),
    USDC: formatAmount(decodeHex(tokenBalance, ABI_UINT256), 6),
  };
}

export async function runBalances(
  args,
  { fetcher = globalThis.fetch, write = console.log, writeError = console.error } = {},
) {
  if (args.length === 0 || (args.length === 1 && args[0] === '--help')) {
    write(HELP);
    return 0;
  }

  const [networkName, address] = args;
  if (args.length !== 2 || !validEvmInput(networkName, address)) {
    writeError('Invalid network or public address. Run node balances.mjs --help.');
    return 1;
  }

  try {
    const balances = await readBalances(networkName, address, fetcher);
    write(JSON.stringify(balances, null, 2));
    return 0;
  } catch {
    writeError('Could not read balances from the RPC provider.');
    return 1;
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  process.exitCode = await runBalances(process.argv.slice(2));
}
