# One wallet for multiple networks

Static analysis of public sources · December 29, 2026

**Recommendation.** Use one profile with several accounts. Identify each account's network, authorization method, and tested capabilities. Users can see their positions together and choose a network when they transact. Each account can retain its own address and recovery method, and spendable balances remain specific to the account and network.

## Findings from four repositories

### Rabby · EVM transaction approval

The extension routes page requests through an extension intermediary to the background process and user interface. The provider controller limits account visibility according to site permissions and lock status. When a transaction request includes a chain ID, the controller checks that the network matches. It also checks the sending account. [Extension architecture](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/README.md#L57-L100) · [Provider controller](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/src/background/controller/provider/controller.ts#L579-L639)

Rabby's approval component calls a pre-execution service to read balance changes. A similar approval screen would need its own simulation service. If estimation fails or the transaction changes, an online version should invalidate the old preview and mark the outcome as unknown. The Voyager demo calculates balance deductions using fixed fees. [SignTx](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/src/ui/views/Approval/components/SignTx.tsx#L1330-L1415)

### Cake Wallet · accounts, network modules, and recovery

The official site points to `cake-tech/cake_wallet`. The source groups multiple wallets through `WalletGroup` and defines a common interface for balances, synchronization, addresses, history, and transactions through `WalletBase`. The type list distinguishes Electrum and EVM families. Confirm feature availability for each release separately. [Official site](https://cakewallet.com/) · [WalletGroup](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/lib/entities/wallet_group.dart#L3-L21) · [WalletBase](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_core/lib/wallet_base.dart#L19-L108) · [Wallet types](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_core/lib/wallet_type.dart#L9-L47)

The Bitcoin module stores path and script type information and distinguishes Electrum and BIP39. The Monero module handles Polyseed, BIP39, and legacy recovery formats and takes the restore block height into account. Preserve the original backups for existing accounts. Creating a new Voyager profile leaves existing assets and recovery procedures in place. For new accounts that share one backup, test recovery from a clean installation using test vectors for each format before promising coverage. [Bitcoin](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_bitcoin/lib/bitcoin_wallet_service.dart#L41-L61) · [Monero](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_monero/lib/monero_wallet_service.dart#L344-L427)

### Meteor · NEAR integration

The Meteor organization hosts multiple projects. Its `meteor-public` repository supports communication and integration, with a security document limited to local account storage. The SDK connects applications to Meteor and includes the network in signing requests. The execution flow can return the result of an already submitted transaction or request approval in Meteor. Voyager must distinguish these outcomes to prevent duplicate submissions. The complete Meteor application source remains unverified across the two repositories reviewed here. [Meteor organization](https://github.com/Meteor-Wallet) · [meteor-public](https://github.com/Meteor-Wallet/meteor-public/blob/2c70bf5aa07fcada1e31690df6d3b52467089f29/readme.md#L5-L14) · [Security documentation](https://github.com/Meteor-Wallet/meteor-public/blob/2c70bf5aa07fcada1e31690df6d3b52467089f29/meteor-v2/SECURITY-PUBLIC.md#L1-L17) · [SDK](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/readme.md) · [Signing request](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/packages/meteor-sdk-v1/src/MeteorWallet.ts#L444-L472) · [Execution flow](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/packages/meteor-sdk-v1/src/MeteorWallet.ts#L814-L833)

## Implementation options

**Initial proposal.** Keep an independent interface. Add balance readers per network family before connecting external signers. This would let users keep their existing accounts, though approvals could require switching applications. Cake Wallet's Flutter codebase is the strongest alternative to evaluate for a native self-custody app. Measure the integration effort for one NEAR account and one EVM simulation on Linux before choosing a production platform. The platform decision is still open.

Rabby lists the MIT license and reserves its name and logo. Cake Wallet lists the MIT license. The Meteor SDK repository lists GPL version 3. Voyager's demo was written independently and includes no code, logos, or dependencies from these projects. Before reusing code, verify the licenses of the packages you plan to distribute and their dependencies. [Rabby license](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/LICENSE) · [Cake Wallet license](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/LICENSE.md) · [Meteor SDK license](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/LICENSE)

## Verification to date

| Scope | Tested in Voyager | Evidence still needed |
| --- | --- | --- |
| Ethereum and Base | Separate fee simulations and CLI lookups of ETH and USDC for one public address | Test provider delays and block changes before finality, and verify that live balances appear separately from the simulation. |
| Bitcoin | Lookup of confirmed BTC for one address and arithmetic to the satoshi | Verify output ownership, change addresses, script types, and fee estimates on a test network. |
| Solana and NEAR | Lookup of SOL and a named NEAR account with full numeric precision | Test account identity, fees, execution results, and signer compatibility on each network. |
| Monero | Restricted local RPC with an empty testnet wallet in offline mode | Test local synchronization, recovery, locked balances, and spendable balances with test data. |
| Other tokens, NFTs, staking, swaps, and bridges | Pending implementation | Identify asset standards and permissions, then test each operation before making it available. |

Circle lists different USDC contracts for Ethereum and Base. The demo distinguishes synthetic assets by network and symbol. In a profile with several accounts, each position identifier must include network, account, asset type, and contract or mint when applicable. If a source is out of sync, show the time of the lookup and mark the balance as unavailable. Reserve zero for a successful result of zero. [Circle's USDC contract addresses](https://developers.circle.com/stablecoins/usdc-contract-addresses)

## Public balance verification

On December 29, 2026, the original prototype CLI looked up ETH and USDC for the sample address ending in `dEaD` listed in the [README](README.md). The results from PublicNode at Ethereum block 26735413 and Base at block 76750923 were checked against separate JSON-RPC requests to `eth.drpc.org` and `base.drpc.org` at the same block numbers. All four balances matched to the smallest unit. This verified two point-in-time lookups. The provider comparison was a separate check. Running the CLI again selects the latest block. [PublicNode](https://ethereum.publicnode.com/) · [Base](https://docs.base.org/get-started/connect-to-base)

On January 1, 2027, the CLI looked up the same address on Arbitrum at block 538636211, Optimism at block 161601940 and Polygon at block 100064744. Separate requests to `arbitrum.drpc.org`, `optimism.drpc.org` and `polygon.drpc.org` at the same block numbers returned the same six balances to the smallest unit.

On the same day, the [transaction reader](crates/live/src/history.rs) read the whole history of four public Bitcoin addresses from Blockstream, with 9, 22, 27 and 230 confirmed transactions. Each history added up to the balance that Blockstream reports for the address, to the satoshi. Both come from one service, so this checks the reader and not the service.

## Method and limits

This analysis used official sites, Circle documentation, and source files from the four Git revisions linked above. We read the source without running the upstream applications or installation scripts. Service testing, recovery of real accounts, and an audit of key storage were outside the scope of this review.
