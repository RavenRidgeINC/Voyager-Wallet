// Explicit, one-shot handoff. Never forward a wallet address or a credential to the renderer.
import { pathToFileURL } from 'node:url';
import { lookup } from './dashboard.mjs';

export async function snapshot(args, reader = lookup) {
  const [chain, address = ''] = args;
  const local = chain === 'monero';
  if (!['ethereum', 'base', 'bitcoin', 'solana', 'near', 'monero'].includes(chain)
      || args.length !== (local ? 1 : 2) || (!local && !address)) {
    throw new Error('Invalid snapshot arguments');
  }
  const { balances } = await reader(chain, address);
  return {
    version: 1, chain, observed_at: Math.floor(Date.now() / 1000),
    balances: balances.map(({ symbol, amount }) => ({ symbol, amount })),
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2);
  if (!args.length || args[0] === '--help') {
    console.error('Usage: node snapshot.mjs <ethereum|base|bitcoin|solana|near> <public-address> OR node snapshot.mjs monero');
    console.error('Public providers receive your address and IP. Arguments may appear in shell history. Monero requires local wallet RPC.');
  } else {
    try {
      console.log(JSON.stringify(await snapshot(args)));
    } catch {
      console.error('Snapshot unavailable. Verify the network and public input or local wallet configuration.');
      process.exitCode = 1;
    }
  }
}
