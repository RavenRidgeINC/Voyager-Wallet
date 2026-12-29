import { randomBytes } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { pathToFileURL } from 'node:url';
import { readBalances } from './balances.mjs';
import { readMonero } from './monero.mjs';
import { readPublic } from './public-chains.mjs';

const files = new Set(['/live.html', '/live.js', '/live.css', '/index.html', '/app.js', '/app.css', '/core.js']);
const types = { html: 'text/html', js: 'text/javascript', css: 'text/css' };
const networks = new Set(['ethereum', 'base', 'bitcoin', 'solana', 'near', 'monero']);

export async function lookup(chain, address) {
  if (chain === 'monero') return readMonero(process.env.VOYAGER_MONERO_LOGIN_FILE);
  if (chain === 'ethereum' || chain === 'base') {
    const { block, ETH, USDC } = await readBalances(chain, address);
    return { height: 'Block ' + block, balances: [{ symbol: 'ETH', amount: ETH }, { symbol: 'USDC', amount: USDC }] };
  }
  return readPublic(chain, address);
}

async function readInput(req) {
  let body = '';
  for await (const chunk of req) {
    body += chunk;
    if (body.length > 512) throw new Error('Input too long');
  }
  const data = JSON.parse(body);
  if (!networks.has(data?.chain) || typeof data.address !== 'string'
    || data.address.length > 96 || (data.chain === 'monero') !== (data.address === '')
    || Object.keys(data).length !== 2) throw new Error('Invalid selection');
  return data;
}

export function localDashboard({ read = lookup, entropy = randomBytes } = {}) {
  // Generate fresh session authority before binding. Never fall back to a predictable value.
  const session = entropy(32).toString('hex');
  if (!/^[0-9a-f]{64}$/.test(session)) throw new Error('Session unavailable');
  let pending = 0;
  const server = createServer({ requestTimeout: 15000, headersTimeout: 10000 }, async (req, res) => {
    const host = '127.0.0.1:' + req.socket.localPort;
    const path = req.url === '/' ? '/live.html' : req.url;
    res.setHeader('Cache-Control', 'no-store');
    res.setHeader('Referrer-Policy', 'no-referrer');
    res.setHeader('X-Content-Type-Options', 'nosniff');
    res.setHeader('Cross-Origin-Resource-Policy', 'same-origin');
    const connect = path === '/live.html' ? "'self'" : "'none'";
    res.setHeader('Content-Security-Policy', "default-src 'none'; script-src 'self'; style-src 'self'; connect-src "
      + connect + "; frame-ancestors 'none'; base-uri 'none'; form-action 'none'");
    const json = (status, payload) => {
      res.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8' });
      res.end(JSON.stringify(payload));
    };
    if (req.headers.host !== host) return json(403, { error: 'Invalid host.' });
    if (req.method === 'GET' && files.has(path)) {
      try {
        const bytes = await readFile(new URL('.' + path, import.meta.url));
        res.writeHead(200, { 'Content-Type': types[path.split('.').pop()] + '; charset=utf-8' });
        return res.end(bytes);
      } catch {
        return json(404, { error: 'File unavailable.' });
      }
    }
    if (req.method !== 'POST' || path !== '/api/balances') return json(404, { error: 'Not found.' });
    if (req.headers.origin !== 'http://' + host || req.headers['x-voyager'] !== '1'
      || req.headers['x-voyager-session'] !== session || req.headers['content-type']?.split(';')[0] !== 'application/json') {
      return json(403, { error: 'Reopen the session link printed in the terminal.' });
    }
    let input;
    try { input = await readInput(req); }
    catch { return json(400, { error: 'Check the network and public address.' }); }
    if (pending >= 6) return json(429, { error: 'Wait for an earlier balance check to finish.' });
    pending++;
    try {
      const data = await read(input.chain, input.address);
      return json(200, { ...data, at: new Date().toISOString() });
    } catch (error) {
      if (error instanceof TypeError && error.message === 'Invalid address') {
        return json(400, { error: 'The public address format does not match the network.' });
      }
      const message = input.chain === 'monero'
        ? 'The local wallet is not ready. Check the RPC connection, login file, and wallet sync.'
        : 'Balance unavailable. Check the address and try again later.';
      return json(502, { error: message });
    } finally { pending--; }
  });
  return { server, session };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { server, session } = localDashboard();
  server.on('error', () => { console.error('Could not start the local dashboard. Check port 8787.'); process.exitCode = 1; });
  server.listen(8787, '127.0.0.1', () => {
    console.log('Open this local link and keep it private. Press Ctrl+C to stop.');
    console.log('http://127.0.0.1:8787/live.html#' + session);
  });
}
