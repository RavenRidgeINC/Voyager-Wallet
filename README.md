# Voyager Wallet

[![Offline tests](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml/badge.svg)](https://github.com/RavenRidgeINC/Voyager-Wallet/actions/workflows/test.yml)

**Prototype for public review.** An audit is required before use with real funds. [Contributing](CONTRIBUTING.md) · [Private reporting](SECURITY.md)

Voyager shows balances from several networks in one place, with read-only access. You add public addresses and see what they hold. A separate sample wallet uses synthetic balances. The apps cannot generate recovery phrases, import wallet private keys, sign transactions or send funds. An isolated [native BIP39 library](docs/entropy.md) is tested separately and excluded from every app.

![The web app with made-up accounts: the list of accounts in light, and an address as a QR code in dark](docs/images/web-wide.png)

## Web app

The [web app](docs/web.md) is Rust compiled to WebAssembly. It works from phone to desktop width. Add public addresses, check their balances, see the transactions of a Bitcoin address, show an address as a QR code, or try the offline sample wallet with its fee calculator and fake address warning.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
cargo fetch --locked --target wasm32-unknown-unknown
scripts/web-build.sh
python3 -m http.server --directory target/web --bind 127.0.0.1 8080
```

Accounts are saved in the browser that added them, in up to 20 wallets. Each wallet is offline or online, and offline is the default. Voyager contacts no provider about an offline wallet, so its balances come from files. Opening the page asks no provider for anything either. In an online wallet a check starts only after you confirm it, next to the names of the services that will see the addresses and your IP. Solana's public provider refuses requests from web pages, so Solana needs a balance file from the CLI, and so does Monero.

The web app is the only part of Voyager with JavaScript: a short loader in `index.html` and the bindings that `wasm-bindgen` generates during the build. The [JavaScript policy](docs/controls.md#javascript) limits it to those two, and CI checks the built site.

## Native Android preview

The [Android app](docs/android.md) uses Jetpack Compose and the Rust core through JNI. It has the same accounts, address checks, QR codes and sample wallet as the web app, and up to 20 wallets. It has no Internet permission, so every wallet is offline and balances come from local files written by `voyager snapshot`, shown with their reported UTC time. Android does not fetch balances, create keys or sign transactions.

The preview targets Android 9 and newer on ARM64 and x86-64. [Rebuild the APK and check the test signature](docs/android.md#rebuild-from-a-commit) before installing it on a test device. There is no production signing identity.

## Rust desktop and CLI

The Linux desktop uses GPUI on X11 and the same dependency-free Rust balance rules as Android. The desktop and CLI need no JavaScript runtime and start no local HTTP server.

On Ubuntu 24.04, install Rust using rustup. The toolchain file selects Rust 1.101.0. A working X11 session and Vulkan driver are required to open a window.

```sh
sudo apt-get install build-essential pkg-config libfontconfig1-dev libxkbcommon-x11-dev libxcb1-dev libx11-xcb-dev libvulkan-dev
cargo fetch --locked --target x86_64-unknown-linux-gnu
cargo build --frozen -p voyager-desktop -p voyager-live
target/debug/voyager-desktop
```

### Offline demo

The app starts offline. Choose a network, toggle **Hide amounts** or use the fee simulator with a sample amount. The simulator uses synthetic balances and fixed fees. Ethereum, Base, Arbitrum and Optimism each have separate ETH and USDC balances. Polygon has POL and USDC. A USDC preview uses the ETH or POL reserve on the same network. The XMR amount plus its fee must fit the unlocked sample balance. The remaining total includes locked XMR. No transaction is built or submitted.

```sh
target/debug/voyager preview bitcoin BTC 0.08418499
target/debug/voyager preview ethereum USDC 10,25
```

### Offline native review

Enter a recipient and amount in the desktop demo, or use **Review** in the Android sample wallet. Both use the same Rust checks. The CLI also accepts narrowly defined transfer, EVM and NEAR requests on stdin. [Examples, reference evidence and limitations](docs/native-review.md). This feature uses sample balances and fixed fees. It cannot authorize a transaction.

### Live balances

1. Select **Live balances** or start with `target/debug/voyager-desktop --live`. Opening the screen does not send a request.
2. Choose a network and type or paste a public address or named NEAR account. **Use sample** fills a public example. Never enter a private key or recovery phrase. Format checks cannot reliably distinguish secrets from public data.
3. Check the provider and consent to one lookup, then choose **Check balance**. The public provider sees your address or account name and IP. Several requests from the same connection can link accounts. Monero uses a local wallet instead.
4. Switch networks to check another balance. Each network retains its latest result in memory. A failed lookup replaces that network's old data with an error. **Clear all** discards results and ignores outstanding responses. It cannot recall requests already sent.
5. Treat provider results as unverified. A balance can differ from the spendable amount. The demo, live reads and imported snapshots are separate.

| Network | What you see | Source and limits |
| --- | --- | --- |
| Ethereum and Base | ETH and USDC for one address | [PublicNode](https://ethereum.publicnode.com/) and [Base](https://docs.base.org/get-started/connect-to-base). Both balances for each network use the same block number. |
| Arbitrum and Optimism | ETH and USDC for one address | PublicNode for [Arbitrum](https://arbitrum.publicnode.com/) and [Optimism](https://optimism.publicnode.com/). Same block rule. Counts native USDC only, not bridged USDC.e. |
| Polygon | POL and USDC for one address | [PublicNode](https://polygon.publicnode.com/). Same block rule. Counts native USDC only, not bridged USDC.e. |
| Bitcoin | Confirmed BTC at one mainnet address | [Blockstream Esplora](https://github.com/Blockstream/esplora/blob/master/API.md). Excludes mempool activity and any other change addresses. |
| Solana | Native SOL in one account | [Solana getBalance](https://solana.com/docs/rpc/http/getbalance) with `finalized` commitment. SPL tokens are outside the current scope. |
| NEAR | Balance for one named account and its locked amount, if any | [FASTNEAR](https://docs.near.org/api/rpc/providers), using [view_account](https://docs.near.org/api/rpc/contracts) with `final` finality. The displayed balance is before storage reserve deductions and excludes tokens. |
| Monero | Total and unlocked XMR across all accounts in the local wallet | [Wallet RPC](https://www.getmonero.org/resources/developer-guides/wallet-rpc.html#get_balance). The total already includes the unlocked amount. |

### CLI and snapshot export

Each of the following examples makes one live lookup using a public sample. Running the command authorizes the request. Shell history and process listings may retain the arguments. Use the desktop for interactive input.

```sh
target/debug/voyager balances ethereum 0x000000000000000000000000000000000000dEaD
target/debug/voyager balances base 0x000000000000000000000000000000000000dEaD
snapshot=$(mktemp --suffix=.json)
target/debug/voyager snapshot near wrap.near > "$snapshot"
target/debug/voyager-desktop --check < "$snapshot"
target/debug/voyager-desktop --snapshot < "$snapshot"
```

On Ethereum, Base, Arbitrum and Optimism, `balances` returns `network`, `block`, `ETH` and `USDC` as string fields. On Polygon, `POL` replaces `ETH`. For other networks it includes the provider height or confirmation label. `snapshot` emits only the version, network, UTC Unix timestamp and exact decimal balances. The Android picker accepts that file. A snapshot can still reveal financial information. Imported mode never refreshes or queries a provider. Run `target/debug/voyager --help` for usage.

The [public readers](crates/live/src/public.rs) check the EVM chain ID and block before disclosing the address, then use that block for both the network's own coin and USDC. The contracts follow [Circle's list](https://developers.circle.com/stablecoins/usdc-contract-addresses). If either request fails, no partial balance is returned. Bitcoin checks the mainnet address encoding. Solana requires a 32-byte public address. NEAR accepts named accounts only.

### Optional Monero support on Linux

An XMR public address alone cannot provide a balance. Run your own `monero-wallet-rpc` service with a test wallet already open and synchronized to the correct network. Bind the service to loopback only with `--restricted-rpc`, `--rpc-bind-ip 127.0.0.1`, and `--rpc-bind-port 18082`. Keep default authentication enabled so the service creates a login file. Keep the port inaccessible from the network.

Select the generated file owned by the current user with mode `0400` or `0600`. Supply only its path.

```sh
VOYAGER_MONERO_LOGIN_FILE=/path/to/monero-wallet-rpc.18082.login target/debug/voyager-desktop --live
```

The [local adapter](crates/live/src/monero.rs) calls only `get_height` and `get_balance`. It reads the file on demand, rejects symlinks and uses HTTP Digest on IPv4 loopback. Check the wallet network and synchronization separately. A view-only wallet may count spent outputs until key images are imported.

## Verification

```sh
scripts/check-native-source.sh
scripts/sast-web.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --frozen --no-deps -- -D warnings
cargo test --workspace --frozen
python3 scripts/inventory.py
```

The tests use fixtures and an ephemeral loopback server. They do not require real accounts. The inventory requires Python 3.11+ and the locked Linux sources above. The [control map](docs/controls.md) covers build and release limits. The [architecture review](RESEARCH.md) describes the reference wallets and their licenses.
