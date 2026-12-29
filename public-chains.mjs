import { createHash } from 'node:crypto';

const BITCOIN_URL = 'https://blockstream.info/api/address/';
const SOLANA_URL = 'https://api.mainnet-beta.solana.com';
const NEAR_URL = 'https://rpc.mainnet.fastnear.com';
const BASE58 = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
const BECH32 = 'qpzry9x8gf2tvdw0s3jn54khce6mua7l';
const BECH32_GENERATORS = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
const UINT_DECIMAL = /^(?:0|[1-9][0-9]{0,38})$/;
const MAX_UINT64 = (1n << 64n) - 1n;
const MAX_UINT128 = (1n << 128n) - 1n;
const TIMEOUT_MS = 10_000;

function decodeBase58(value) {
  let number = 0n;
  for (const char of value) {
    const digit = BASE58.indexOf(char);
    if (digit === -1) return null;
    number = number * 58n + BigInt(digit);
  }
  const leadingZeros = value.match(/^1*/)[0].length;
  if (number === 0n) return Buffer.alloc(leadingZeros);

  const hex = number.toString(16);
  const bytes = Buffer.from(hex.length % 2 === 0 ? hex : `0${hex}`, 'hex');
  return Buffer.concat([Buffer.alloc(leadingZeros), bytes]);
}

function validLegacyBitcoinAddress(address) {
  const decoded = decodeBase58(address);
  if (decoded?.length !== 25 || (decoded[0] !== 0 && decoded[0] !== 5)) return false;

  const payload = decoded.subarray(0, 21);
  const checksum = decoded.subarray(21);
  const payloadHash = createHash('sha256').update(payload).digest();
  return createHash('sha256').update(payloadHash).digest().subarray(0, 4).equals(checksum);
}

function validSegwitAddress(address) {
  if (address.length < 14 || address.length > 90) return false;
  const lowercase = address.toLowerCase();
  if (!lowercase.startsWith('bc1') || (address !== lowercase && address !== address.toUpperCase())) {
    return false;
  }
  const data = Array.from(lowercase.slice(3), char => BECH32.indexOf(char));
  if (data.includes(-1)) return false;

  const version = data[0];
  const program = data.slice(1, -6);
  const padding = (program.length * 5) % 8;
  const byteLength = Math.floor((program.length * 5) / 8);
  if (version > 16 || byteLength < 2 || byteLength > 40 || padding > 4) return false;
  if ((program.at(-1) & ((1 << padding) - 1)) !== 0) return false;
  if (version === 0 && byteLength !== 20 && byteLength !== 32) return false;

  // The first five values are the Bech32 expansion of the mainnet prefix 'bc'.
  let checksum = 1;
  for (const digit of [3, 3, 0, 2, 3, ...data]) {
    const high = checksum >>> 25;
    checksum = ((checksum & 0x1ffffff) << 5) ^ digit;
    for (const [index, generator] of BECH32_GENERATORS.entries()) {
      if ((high >>> index) & 1) checksum ^= generator;
    }
  }
  return checksum === (version === 0 ? 1 : 0x2bc830a3);
}

function normalizeBitcoinAddress(address) {
  if (/^[13][1-9A-HJ-NP-Za-km-z]{25,34}$/.test(address) && validLegacyBitcoinAddress(address)) {
    return address;
  }
  if (/^bc1[0-9a-z]+$/i.test(address) && validSegwitAddress(address)) {
    return address.toLowerCase();
  }
  throw new TypeError('Invalid address');
}

function validNearAccount(address) {
  return address.length >= 2 && address.length <= 64
    && /^[a-z0-9]+(?:[_.-][a-z0-9]+)*$/.test(address)
    // An implicit address shares the shape of a raw hex secret. Accept named accounts only.
    && !/^(?:[a-f0-9]{64}|0x[a-f0-9]{40})$/.test(address);
}

function isRecord(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function readUint(value, maximum) {
  if (typeof value !== 'bigint' || value < 0n || value > maximum) {
    throw new Error('Invalid unsigned integer');
  }
  return value;
}

function readNearAmount(value) {
  if (typeof value !== 'string' || !UINT_DECIMAL.test(value)) {
    throw new Error('Invalid NEAR amount');
  }
  return readUint(BigInt(value), MAX_UINT128);
}

function formatAmount(value, decimals) {
  const digits = value.toString().padStart(decimals + 1, '0');
  const whole = digits.slice(0, -decimals);
  const fraction = digits.slice(-decimals).replace(/0+$/, '');
  return fraction ? `${whole}.${fraction}` : whole;
}

async function fetchJson(fetcher, url, options) {
  const response = await fetcher(url, {
    ...options,
    redirect: 'error',
    cache: 'no-store',
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!response.ok || response.redirected) throw new Error('Invalid HTTP response');

  // Recover integer literals before JS Number rounding can affect balances or heights.
  return JSON.parse(await response.text(), (_key, value, context) => {
    if (typeof value === 'number' && UINT_DECIMAL.test(context?.source)) {
      return BigInt(context.source);
    }
    return value;
  });
}

async function rpc(fetcher, url, method, params) {
  const message = await fetchJson(fetcher, url, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
  });
  if (!isRecord(message) || message.jsonrpc !== '2.0' || message.id !== 1n
    || Object.hasOwn(message, 'error') || !isRecord(message.result)) {
    throw new Error('Invalid JSON-RPC response');
  }
  return message.result;
}

async function readBitcoin(fetcher, address) {
  const message = await fetchJson(fetcher, `${BITCOIN_URL}${address}`, { method: 'GET' });
  if (!isRecord(message) || message.address !== address || !isRecord(message.chain_stats)) {
    throw new Error('Invalid Bitcoin response');
  }
  const funded = readUint(message.chain_stats.funded_txo_sum, MAX_UINT64);
  const spent = readUint(message.chain_stats.spent_txo_sum, MAX_UINT64);
  if (spent > funded) throw new Error('Invalid Bitcoin balance');

  return {
    height: 'Terkonfirmasi',
    balances: [{ symbol: 'BTC', amount: formatAmount(funded - spent, 8) }],
  };
}

async function readSolana(fetcher, address) {
  const result = await rpc(fetcher, SOLANA_URL, 'getBalance', [address, { commitment: 'finalized' }]);
  if (!isRecord(result.context)) throw new Error('Invalid Solana response');
  const slot = readUint(result.context.slot, MAX_UINT64);
  const balance = readUint(result.value, MAX_UINT64);
  return {
    height: `Slot ${slot}`,
    balances: [{ symbol: 'SOL', amount: formatAmount(balance, 9) }],
  };
}

async function readNear(fetcher, address) {
  const result = await rpc(fetcher, NEAR_URL, 'query', {
    request_type: 'view_account',
    finality: 'final',
    account_id: address,
  });
  const block = readUint(result.block_height, MAX_UINT64);
  const balance = readNearAmount(result.amount);
  const locked = readNearAmount(result.locked);
  const balances = [{ symbol: 'NEAR', amount: formatAmount(balance, 24) }];
  if (locked > 0n) balances.push({ symbol: 'NEAR terkunci', amount: formatAmount(locked, 24) });
  return { height: `Blok ${block}`, balances };
}

export async function readPublic(chain, address, fetcher = globalThis.fetch) {
  if (typeof address !== 'string') throw new TypeError('Invalid address');

  let reader;
  switch (chain) {
    case 'bitcoin':
      address = normalizeBitcoinAddress(address);
      reader = readBitcoin;
      break;
    case 'solana':
      if (address.length < 32 || address.length > 44 || decodeBase58(address)?.length !== 32) {
        throw new TypeError('Invalid address');
      }
      reader = readSolana;
      break;
    case 'near':
      if (!validNearAccount(address)) throw new TypeError('Invalid address');
      reader = readNear;
      break;
    default:
      throw new TypeError('Invalid chain');
  }

  try {
    return await reader(fetcher, address);
  } catch {
    throw new Error('Unable to read public balance');
  }
}
