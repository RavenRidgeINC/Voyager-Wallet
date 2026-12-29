'use strict';

const networks = {
  ethereum: {
    name: 'Ethereum',
    provider: 'ethereum-rpc.publicnode.com',
    scope: 'Saldo ETH dan USDC di Ethereum.',
    example: '0x000000000000000000000000000000000000dEaD',
  },
  base: {
    name: 'Base',
    provider: 'mainnet.base.org',
    scope: 'Saldo ETH dan USDC di Base.',
    example: '0x000000000000000000000000000000000000dEaD',
  },
  bitcoin: {
    name: 'Bitcoin',
    provider: 'blockstream.info',
    scope: 'Saldo BTC terkonfirmasi untuk satu alamat.',
    example: '1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa',
  },
  solana: {
    name: 'Solana',
    provider: 'api.mainnet-beta.solana.com',
    scope: 'Saldo SOL native.',
    example: '11111111111111111111111111111111',
  },
  near: {
    name: 'NEAR',
    provider: 'rpc.mainnet.fastnear.com',
    scope: 'Saldo NEAR untuk akun bernama seperti wrap.near.',
    example: 'wrap.near',
  },
  monero: {
    name: 'Monero',
    provider: '127.0.0.1:18082',
    scope: 'Saldo XMR dari seluruh akun wallet RPC lokal. Pastikan wallet sudah sinkron. Wallet view-only dapat masih menghitung output yang sudah dibelanjakan jika key image belum diimpor.',
  },
};

const byId = id => document.getElementById(id);
const form = byId('balance-form');
const chainInput = byId('chain');
const addressInput = byId('address');
const consent = byId('consent');
const checkButton = byId('check-balance');
const clearButton = byId('clear-all');
const status = byId('status');
const resultsList = byId('results');
const results = new Map();
const pending = new Map();
const safeError = 'Saldo gagal dibaca. Periksa server lokal lalu coba lagi.';
const localTime = new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeStyle: 'medium' });

function launchSession() {
  if (location.protocol !== 'http:' || location.hostname !== '127.0.0.1') return '';

  const tokenPattern = /^[a-f0-9]{64}$/;
  const launchToken = location.hash.slice(1);
  if (location.hash) history.replaceState(null, '', location.pathname + location.search);

  if (tokenPattern.test(launchToken)) {
    try {
      sessionStorage.setItem('voyager-session', launchToken);
    } catch {
      // The link still authorizes reads in this page when storage is unavailable.
    }
    return launchToken;
  }

  try {
    const savedToken = sessionStorage.getItem('voyager-session') || '';
    return tokenPattern.test(savedToken) ? savedToken : '';
  } catch {
    return '';
  }
}

const session = launchSession();

function updateControls() {
  const busy = pending.has(chainInput.value);
  checkButton.disabled = busy;
  checkButton.textContent = busy ? 'Memeriksa saldo…' : 'Periksa saldo';
  clearButton.disabled = !results.size && !addressInput.value && !consent.checked;
}

function resetConsent() {
  consent.checked = false;
  addressInput.removeAttribute('aria-invalid');
  byId('address-error').textContent = '';
  updateControls();
}

function showNetwork() {
  const network = networks[chainInput.value];
  const needsAddress = Boolean(network.example);
  byId('address-field').hidden = !needsAddress;
  addressInput.disabled = !needsAddress;
  addressInput.required = needsAddress;
  addressInput.value = '';
  byId('address-label').textContent = chainInput.value === 'near' ? 'Nama akun NEAR' : 'Alamat publik';
  byId('provider').textContent = network.provider;
  byId('scope').textContent = network.scope;
  byId('privacy').textContent = needsAddress
    ? 'Penyedia menerima alamat publik atau nama akun yang Anda masukkan dan dapat melihat IP koneksi server lokal Anda.'
    : 'Permintaan saldo ditujukan ke wallet RPC pada perangkat ini. Tidak ada alamat yang perlu dimasukkan.';
  byId('consent-label').textContent = needsAddress
    ? 'Saya setuju mengirim alamat publik atau nama akun ke penyedia di atas untuk satu pembacaan.'
    : 'Saya setuju membaca saldo wallet RPC lokal sekali.';
  resetConsent();
}

function element(tag, value, className) {
  const node = document.createElement(tag);
  if (value !== undefined) node.textContent = value;
  if (className) node.className = className;
  return node;
}

function renderResults() {
  byId('empty').hidden = results.size > 0;
  const rows = [];
  for (const [chain, result] of Array.from(results).reverse()) {
    const network = networks[chain];
    const row = element('li');
    row.dataset.chain = chain;
    row.dataset.state = result.state;
    const stateLabels = { loading: 'Memeriksa…', success: 'Tercatat', error: 'Gagal' };
    const heading = element('div', undefined, 'result-heading');
    heading.append(element('h3', network.name), element('span', stateLabels[result.state], 'result-state'));
    row.append(heading);

    if (result.state === 'success') {
      const context = element('p', undefined, 'result-context');
      const target = result.address ? element('code', result.address) : element('span', 'Semua akun lokal');
      context.append(target, ` · ${result.height}`);
      row.append(context);
      const balances = element('dl', undefined, 'balances');
      for (const { symbol, amount } of result.balances) {
        const balance = element('div');
        balance.append(element('dt', symbol), element('dd', amount.replace('.', ',')));
        balances.append(balance);
      }
      row.append(balances);
    }
    if (result.state === 'error') row.append(element('p', result.error, 'result-error'));

    const timestamp = element('time', localTime.format(new Date(result.at)));
    timestamp.dateTime = result.at;
    const timeContext = element('p', undefined, 'result-context');
    timeContext.append(result.state === 'loading' ? 'Dimulai ' : 'Diperiksa ', timestamp);
    row.append(timeContext);
    rows.push(row);
  }
  resultsList.replaceChildren(...rows);
  updateControls();
}

function hasBalances(data) {
  return data
    && typeof data.height === 'string' && data.height.length > 0
    && typeof data.at === 'string' && Number.isFinite(Date.parse(data.at))
    && Array.isArray(data.balances) && data.balances.length > 0
    && data.balances.every(balance => balance
      && typeof balance.symbol === 'string' && balance.symbol.length > 0
      && typeof balance.amount === 'string' && /^\d+(?:\.\d+)?$/.test(balance.amount));
}

async function checkBalance(event) {
  event.preventDefault();
  const chain = chainInput.value;
  if (!session || !consent.checked || !Object.hasOwn(networks, chain) || pending.has(chain)) return;

  const name = networks[chain].name;
  const address = chain === 'monero' ? '' : addressInput.value.trim();
  if (chain !== 'monero' && (!address || /\s/.test(address))) {
    addressInput.setAttribute('aria-invalid', 'true');
    byId('address-error').textContent = 'Masukkan satu alamat publik atau nama akun NEAR tanpa spasi.';
    addressInput.focus();
    return;
  }

  const controller = new AbortController();
  pending.set(chain, controller);
  results.delete(chain);
  results.set(chain, { state: 'loading', at: new Date().toISOString() });
  resetConsent();
  renderResults();
  status.textContent = `Memeriksa saldo ${name}.`;

  let result;
  try {
    const response = await fetch('/api/balances', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-Voyager': '1',
        'X-Voyager-Session': session,
      },
      body: JSON.stringify({ chain, address }),
      signal: controller.signal,
      cache: 'no-store',
      redirect: 'error',
      credentials: 'omit',
      referrer: location.origin,
      referrerPolicy: 'same-origin',
    });
    const data = await response.json();
    if (!response.ok) {
      const error = typeof data?.error === 'string' && data.error.trim() ? data.error : safeError;
      result = { state: 'error', error, at: new Date().toISOString() };
    } else if (hasBalances(data)) {
      result = { state: 'success', address, height: data.height, balances: data.balances, at: data.at };
    }
  } catch {
    if (controller.signal.aborted) return;
  }

  if (pending.get(chain) !== controller) return;
  pending.delete(chain);
  result ??= { state: 'error', error: safeError, at: new Date().toISOString() };
  results.set(chain, result);
  renderResults();
  status.textContent = result.state === 'success' ? `Saldo ${name} tercatat.` : `Gagal membaca saldo ${name}.`;
}

function clearAll() {
  for (const controller of pending.values()) controller.abort();
  pending.clear();
  results.clear();
  form.reset();
  showNetwork();
  renderResults();
}

if (session) {
  chainInput.addEventListener('change', showNetwork);
  addressInput.addEventListener('input', resetConsent);
  consent.addEventListener('change', updateControls);
  byId('use-example').addEventListener('click', () => {
    addressInput.value = networks[chainInput.value].example;
    resetConsent();
    addressInput.focus();
  });
  form.addEventListener('submit', checkBalance);
  clearButton.addEventListener('click', () => {
    clearAll();
    status.textContent = 'Semua hasil dan alamat telah dihapus dari halaman.';
    chainInput.focus();
  });
  window.addEventListener('pagehide', () => {
    clearAll();
    status.textContent = '';
  });
  showNetwork();
  byId('request-fields').disabled = false;
  byId('launch-note').hidden = true;
}
