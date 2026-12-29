'use strict';

const byId = id => document.getElementById(id);
const positions = Voyager.positions();
const networks = new Set(positions.map(p => p.network));
const filter = byId('filter');
const amount = byId('amount');
const local = value => value.replace('.', ',');
let selected = positions.find(p => p.symbol === 'USDC' && p.network === 'Ethereum') ?? positions[0];

for (const network of networks) filter.add(new Option(network, network));

function updatePreview() {
  byId('result').hidden = true;
  byId('feedback').textContent = '';
  amount.removeAttribute('aria-invalid');
  if (!amount.value) {
    byId('feedback').textContent = 'Masukkan jumlah untuk melihat biaya dan sisa saldo.';
    return;
  }
  try {
    const result = Voyager.preview(selected.id, amount.value);
    byId('sent').textContent = local(result.amount) + ' ' + result.symbol;
    byId('fee').textContent = local(result.fee) + ' ' + result.feeSymbol;
    byId('remaining').textContent = local(result.remaining) + ' ' + result.symbol;
    byId('result').hidden = false;
  } catch (error) {
    amount.setAttribute('aria-invalid', 'true');
    byId('feedback').textContent = error.message;
  }
}

function selectPosition(position) {
  selected = position;
  for (const row of byId('assets').children) {
    row.setAttribute('aria-pressed', String(row.dataset.id === selected.id));
  }
  byId('preview').textContent = selected.symbol + ' · ' + selected.network;
  byId('account').textContent = selected.account;
  byId('unit').textContent = selected.symbol;
  byId('note').textContent = selected.kind === 'token'
    ? 'Biaya diambil dari saldo ETH di ' + selected.network + '. Saldo jaringan lain tetap terpisah.'
    : 'Biaya dipotong dari saldo ' + selected.symbol + ' di ' + selected.network + '.';
  amount.value = '';
  updatePreview();
}

function renderList() {
  const shown = positions.filter(p => !filter.value || p.network === filter.value);
  byId('summary').textContent = shown.length + ' posisi di ' +
    (filter.value || networks.size + ' jaringan');
  byId('assets').replaceChildren();
  for (const p of shown) {
    const row = document.createElement('button');
    row.type = 'button';
    row.dataset.id = p.id;
    row.setAttribute('aria-controls', 'preview');
    const icon = document.createElement('i');
    icon.setAttribute('aria-hidden', 'true');
    icon.textContent = p.symbol.slice(0, 1);
    icon.className = 'coin-' + p.symbol;
    const name = document.createElement('b');
    name.textContent = p.symbol;
    const network = document.createElement('span');
    network.textContent = p.network;
    name.append(network);
    const balance = document.createElement('strong');
    balance.textContent = local(p.amount);
    row.append(icon, name, balance);
    row.addEventListener('click', () => {
      if (p.id !== selected.id) selectPosition(p);
      if (matchMedia('(max-width: 680px)').matches) amount.focus();
    });
    byId('assets').append(row);
  }
  selectPosition(shown.includes(selected) ? selected : shown[0]);
}

filter.addEventListener('change', renderList);
amount.addEventListener('input', updatePreview);
renderList();
