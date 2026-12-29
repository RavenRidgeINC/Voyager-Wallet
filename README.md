# Voyager Wallet

[![Offline tests](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml/badge.svg)](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml)

**Prototype for public review.** An audit is required before use with real funds. [Contributing](CONTRIBUTING.md) · [Private reporting](SECURITY.md)

Voyager displays balances from multiple networks in one dashboard with read-only access. A separate simulator uses synthetic balances. Voyager does not generate recovery phrases, import wallet private keys, sign transactions, or send funds.

## Native Android preview

The [Android app](docs/android.md) uses Jetpack Compose and the Rust core through JNI. Select Ethereum, Base, Bitcoin, Solana, NEAR or Monero in the offline demo. **Open snapshot** displays one local file and its reported UTC timestamp. Android does not fetch balances, create wallets or sign transactions.

The preview targets Android 9 and newer on ARM64 and x86-64. [Rebuild the APK and check the test signature](docs/android.md#rebuild-from-a-commit) before installing it on a test device. There is no production signing identity.

## Native desktop preview

The Linux desktop preview uses [GPUI](https://docs.rs/gpui/0.3.0/gpui/) on X11, with a separate Rust core that has no third-party dependencies. Select a network and toggle **Hide amounts** in the offline demo. The desktop also accepts one read-only snapshot from standard input. Imported data and synthetic balances never appear together.

On Ubuntu 24.04, install Rust using rustup and the following development packages. The checked-in toolchain file selects Rust 1.101.0. Use an X11 desktop with a working Vulkan driver for the window.

```sh
sudo apt-get install build-essential pkg-config libfontconfig1-dev libxkbcommon-x11-dev libxcb1-dev libx11-xcb-dev libvulkan-dev
cargo fetch --locked --target x86_64-unknown-linux-gnu
cargo build --frozen -p voyager-desktop
target/debug/voyager-desktop
```

For a real read, the following command sends the public sample account and the connection IP to FASTNEAR. The adapter passes a version, network, timestamp and balances to the desktop. Never supply recovery material. CLI arguments can appear in shell history.

```sh
node snapshot.mjs near wrap.near | target/debug/voyager-desktop --snapshot
```

Use `--check` instead of `--snapshot` to validate the input without opening a window. Run `node snapshot.mjs --help` for the other networks. The native renderer does not query providers or refresh the snapshot. The timestamp is supplied by the adapter. Check Monero wallet sync and network independently before interpreting a local snapshot. Use the dashboard below for interactive requests.

### Verification

```sh
node --test
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --frozen --no-deps -- -D warnings
cargo test --workspace --frozen
python3 scripts/inventory.py
```

The inventory command requires Python 3.11+ and the locked Linux dependencies above. See the [OWASP control map and release gaps](docs/controls.md).

## Run the local dashboard

Use Node.js 24 or 26. Run this command from the repository root on a trusted computer. No npm installation is required.

```sh
node dashboard.mjs
```

1. Open the session link from the terminal **on the same computer**. The server listens only on `127.0.0.1:8787`. Keep the link and any terminal output or screenshots containing the session token private.
2. Choose a network and select **Use sample**, or enter one public address. Follow the separate instructions below for Monero. Enter public addresses only. Never paste a recovery phrase, a private key, or credentials. Format validation cannot reliably tell secrets from public addresses.
3. Review where the data will be sent and consent to one lookup. Select **Check balance**. The external provider will see the address or account name and your connection's IP address. Every blockchain request requires your action. Looking up several addresses from the same connection can link them to one another.
4. Select another network to add a result. The page shows the latest result for each network along with the time of the lookup. A failed lookup replaces the previous result with a failure message. The displayed amount may differ from what you can spend.
5. Select **Clear all** to remove inputs and results from the page. Requests already sent remain with their recipients. The browser stores the session token in `sessionStorage` to support page reloads. Press Ctrl+C to stop the server and end the session, then close the tab.

| Network | What you see | Source and limits |
| --- | --- | --- |
| Ethereum and Base | ETH and USDC for one address | [PublicNode](https://ethereum.publicnode.com/) and [Base](https://docs.base.org/get-started/connect-to-base). Both balances for each network use the same block number. |
| Bitcoin | Confirmed BTC at one mainnet address | [Blockstream Esplora](https://github.com/Blockstream/esplora/blob/master/API.md). Excludes mempool activity and any other change addresses. |
| Solana | Native SOL in one account | [Solana getBalance](https://solana.com/docs/rpc/http/getbalance) with `finalized` commitment. SPL tokens are outside the current scope. |
| NEAR | Balance for one named account and its locked amount, if any | [FASTNEAR](https://docs.near.org/api/rpc/providers), using [view_account](https://docs.near.org/api/rpc/contracts) with `final` finality. The displayed balance is before storage reserve deductions and excludes tokens. |
| Monero | Total and unlocked XMR across all accounts in the local wallet | [Wallet RPC](https://www.getmonero.org/resources/developer-guides/wallet-rpc.html#get_balance). The total already includes the unlocked amount. |

### Optional Monero support on Linux

An XMR public address alone cannot provide a balance. Run your own `monero-wallet-rpc` service with a test wallet already open and synchronized to the correct network. Bind the service to loopback only with `--restricted-rpc`, `--rpc-bind-ip 127.0.0.1`, and `--rpc-bind-port 18082`. Keep default authentication enabled so the service creates a login file. Keep the port inaccessible from the network.

Choose the generated login file owned by the user who runs the dashboard, with no access for the group or other users (mode `0400` or `0600`). Enter only the **file path**. The system curl must support HTTP Digest authentication.

```sh
VOYAGER_MONERO_LOGIN_FILE=/path/to/monero-wallet-rpc.18082.login node dashboard.mjs
```

The [local adapter](monero.mjs) calls only `get_height` and `get_balance`. The local process reads the login file on request and passes it to curl through standard input. You must open the wallet separately. The dashboard neither imports view keys nor checks sync status against the daemon. Verify the wallet height and network in the wallet itself. A view-only wallet may overstate its balance until key images are imported. The integration test used an empty testnet wallet in offline mode. Mainnet XMR balances remain untested.

## Try the offline demo

Open [index.html](index.html) locally in a browser with JavaScript enabled. Keep all four application files in the same folder. The demo requires no installation or server.

1. Select USDC on Ethereum and enter `10.25`. The simulated remaining balance is 1230.5 USDC. The 0.00126 ETH fee comes from the Ethereum account.
2. Select USDC on Base and enter the same amount. The USDC balance covers the amount, but the Base account has only 0.00004 ETH for a 0.00008 ETH fee. The fee must come from the Base account.
3. Use the network filter to try Bitcoin, Solana, NEAR, and Monero. For a network's native asset, the fee reduces that asset's balance. The demo displays decimal points and accepts either a decimal point or comma in inputs without thousands separators.

Run `node --test` to check integer arithmetic, decimal precision, network separation, input validation, and loading of the demo API. The tests were run with Node.js 26.13.1.

## Command-line option for Ethereum and Base

Run `node balances.mjs --help` for instructions without making a network request. The commands below use a public sample address ending in `dEaD`. Never send funds to that address or enter a private key or recovery phrase.

**Privacy.** A command that includes an address sends that address to the selected RPC provider and reveals your connection's IP address. Command-line arguments may also appear in shell history and process listings. Use only addresses you are willing to disclose publicly.

```sh
node balances.mjs ethereum 0x000000000000000000000000000000000000dEaD
node balances.mjs base 0x000000000000000000000000000000000000dEaD
```

[balances.mjs](balances.mjs) uses [PublicNode](https://ethereum.publicnode.com/) for Ethereum and the [public Base RPC](https://docs.base.org/get-started/connect-to-base) for Base. The USDC contract addresses follow [Circle's list](https://developers.circle.com/stablecoins/usdc-contract-addresses).

1. Check the address format, then match `eth_chainId` to the selected network before sending the address. The format check covers syntax only. It does not establish a valid checksum or ownership.
2. Read the block number with `eth_blockNumber`. Use the same block number for `eth_getBalance` and `eth_call` on the USDC contract.
3. Print JSON with `network`, `block`, `ETH`, and `USDC` as strings to preserve precision. If either balance lookup fails, the process exits with code 1 and prints no partial balances.

Results depend on the RPC provider. The latest block can change before it becomes final, and public services may rate-limit requests. The demo uses its own synthetic data. The [CLI tests](balances.test.mjs) use mock responses and make no external calls.

## Implementation scope

- [core.js](core.js) defines eight positions across six networks, with one synthetic account per network. Two public functions list balances and simulate calculations without changing them.
- [app.js](app.js) connects the selected position to its preview. [app.css](app.css) controls the responsive layout.
- The [architecture and source review](RESEARCH.md) covers Rabby, Cake Wallet, and Meteor, along with license terms, proposed design choices, and testing needed for real-network support.
