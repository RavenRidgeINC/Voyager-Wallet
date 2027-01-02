# Voyager in the browser

The web app shows balances of public addresses and the transactions of Bitcoin addresses. It also has a sample wallet to try things out. It is Rust compiled to WebAssembly. It cannot create a wallet, accept a recovery phrase or private key, sign or send. No site is published from this repository.

## Build and open it

Use Linux with rustup, Bash, Perl and OpenSSL. The toolchain file selects the compiler. The binding generator must have the version in `Cargo.lock`. The build stops and names the right one if it doesn't.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
cargo fetch --locked --target wasm32-unknown-unknown
scripts/web-build.sh
python3 -m http.server --directory target/web --bind 127.0.0.1 8080
```

Open `http://127.0.0.1:8080`. The page needs a server, because browsers don't load modules from a file. Copying an address needs HTTPS or a local address. Without it, Voyager shows the address to select and copy by hand.

[The build script](../scripts/web-build.sh) uses only fetched packages and writes the complete site to `target/web`: one page, one style sheet, one font with its licence, an icon, the generated `voyager.js` and `voyager_bg.wasm`. Two builds from the same commit are the same byte for byte, also from another folder. CI builds twice and compares.

## How it is made

The repository has no JavaScript files. `wasm-bindgen` generates the bindings during the build. The only script written by hand is the short loader at the end of [index.html](../crates/web/static/index.html), which imports the generated file and starts it. The page's policy allows this loader by its hash. The build stops if the two don't match.

[The web crate](../crates/web/src/lib.rs) has two halves. State, pages, saved accounts and texts are plain Rust that also compiles on Linux, where `cargo test -p voyager-web` tests it. `browser` applies them to the document and is the only part that touches storage, the network or the clipboard. Everything from people, files, storage and providers passes one escaping function before it becomes HTML.

A page is a band with its edge, the text on that band and the content below it, each its own element. The home page and the sample wallet are the same code with other accounts. Questions, choices, QR codes and balance files open in the browser's own dialog above the page: a sheet from the bottom up to 680 px, a dialog or menu above that. The dialog keeps the focus inside, closes with Escape and gives the focus back. The planets are drawn by [voyager-drawing](../crates/drawing/src/lib.rs) on a canvas. [One style sheet](../crates/web/static/style.css) has the colours for light and dark, the type and the arrangement.

An address that starts with `0x` works on five networks, and each is an account of its own. Voyager asks which one you mean and doesn't offer those that have the address already.

Accounts may share a name and a network. Where you choose one, each shows its name, its network and a short form of its address that differs from all others in the wallet, or its number, such as **Account 7**, if it has no address. Other lists add that last part only to accounts that would look the same without it. The names screen readers get [come from the same place](../crates/web/src/identity.rs) and always have all three parts.

[One file](../crates/web/src/motion.rs) has every duration and the clock behind them, [another](../crates/web/src/change.rs) how one page gives way to the next. A movement that turns around halfway goes on from where it is with the speed it has. Rust draws the frames, and asks for them only while something moves. With reduced motion everything is at its place at once.

## Wallets

A wallet is a named group of accounts. It holds no keys. There can be up to 20 wallets with 100 accounts between them, and an address can be added once per network. The wallet that is open decides everything on screen. Only the message about an address that is already added names another wallet. A tab keeps the wallet it has open, also when it is loaded again, and a new tab opens the one that was chosen last. A link to an account opens its wallet. The last wallet can't be removed on its own. **Forget everything** removes it with everything else.

Each wallet is offline or online. An offline wallet asks no service about anything. You give it balance files. In an online wallet you can check balances and load transactions. A new visitor chooses on the first page, and Offline is selected. Every new wallet is asked the same, and **Wallet settings** changes it later. Before a wallet goes online, Voyager says which service would learn what. Wallets saved by a version of Voyager without them are in one offline wallet named **My wallet**.

## What is stored

Wallets and accounts are saved in this browser's local storage, in one entry named `voyager-wallet-1`: the name of each wallet and whether it is online, the wallet chosen last, and for each account its name, network, address and the last balance with its time and source. Also saved is whether amounts are hidden. The entry isn't encrypted. Anyone who uses this browser profile, extensions with access to the page, and every page on the same origin can read it. **Forget everything** removes it.

Transactions are never saved. They are gone after a reload, and when their account is removed, here or in another tab.

The format of the entry is version 2, and it keeps the name of version 1. Reading version 1 writes nothing and gives the same result in every tab. The first change that is saved moves everything over at once. A Voyager from before version 2 finds data it can't read and leaves it as it is.

There are no cookies and no other entries. The browser's history keeps the number of the wallet that a tab has open. The page's links contain a number for an account, never its address or name. What you did in the sample wallet, the chosen list and the network filter are gone after a reload.

- What comes back from storage is checked like a file from a stranger: format, sizes, address checksums, amounts, unique numbers. A wallet is online only if the entry says so in exactly the expected way. If anything else is wrong, Voyager says so, shows no accounts and leaves the entry as it is until you forget it.
- If the browser doesn't save a change, the page says so and offers to try again. The change is dropped if another tab forgets everything before that, or if you leave the page.
- A wallet goes online only once that is saved, so a browser that doesn't save leaves it offline. A wallet that goes offline is offline in that tab at once. Until the change is saved, other tabs go by what is stored. A browser that blocks storage altogether keeps nothing, and there the choice holds until you leave the page.
- Open tabs pick up each other's changes. Every change is applied to what is stored at that moment, so two tabs don't erase each other's accounts.
- If another tab removes or changes the wallet you are about to change, nothing is saved and the page says so.
- Text that looks like a recovery phrase or private key is removed from the field and kept nowhere. The field loses the focus, so the rest of a typed phrase goes nowhere either. That check is a guess and will miss some. It covers the first 1,000 characters of a field, and no more than those are kept.
- Characters nobody can see are left out of a name, among them the ones that turn the writing direction around.

## What leaves the device, and when

Opening the page loads its own files. Nothing else is requested until, in an online wallet, you press **Check balance**, **Check all** or **Show transactions** and confirm the question that follows. The question names each service and what it will see. Adding an account or choosing Online asks nobody. Nothing refreshes by itself.

An offline wallet never causes a request, whether by a button, a refresh or an old link. Every request passes one rule in [the app](../crates/web/src/app.rs), and it is asked again right before each single request, including each of the several that one balance or list of transactions takes. Storage is read first, because another tab may have switched the wallet a moment ago. Switching a wallet offline ends its checks, ignores answers that are still on the way and drops its loaded transactions. Balances stay, with their dates.

The page of a Bitcoin account has a button **Show transactions** with a question of its own. Checking a balance doesn't load them. After a yes, **Load older transactions** and **Refresh** ask without a question until the page is loaded again or the wallet goes offline.

| Network | Service | What it is asked |
| --- | --- | --- |
| Ethereum | `ethereum-rpc.publicnode.com` | chain ID, latest block, then ETH and USDC at that block, in four requests |
| Base | `mainnet.base.org` | the same |
| Arbitrum | `arbitrum-one-rpc.publicnode.com` | the same |
| Optimism | `optimism-rpc.publicnode.com` | the same |
| Polygon | `polygon-bor-rpc.publicnode.com` | the same, with POL instead of ETH |
| Bitcoin | `blockstream.info` | confirmed amounts of the address, in one request. For transactions the latest block and the newest 25 in blocks with up to 50 that wait, in two requests. Each older page of 25 is one more. If a page comes back empty, another request asks whether the last transaction still counts. |
| NEAR | `rpc.mainnet.fastnear.com` | the account at the final block, in one request |
| Solana | none | `api.mainnet-beta.solana.com` refuses requests from web pages. Use a balance file from `voyager snapshot solana ADDRESS`. |
| Monero | none | An address can't show a balance. Use a balance file from `voyager snapshot monero`. |

The service sees the address, your IP address and what every browser sends with a request, such as the origin of the page and the browser version. A service that is asked about several addresses can tell that they belong together. The four names ending in `publicnode.com` belong to one service. Voyager sends no cookies and no referrer, follows no redirect, waits at most 10 seconds for each request and reads at most 1 MiB. Transactions get 20 seconds and 8 MiB, because this service sends all inputs and outputs of each. Accounts on the same network are asked about one after the other.

One service can't prove that its answer is right. An answer has to pass the shared balance rules, or the check counts as failed. After a failed check the last known balance stays in the totals, because a total that drops looks like lost money. The list calls that balance the last known one, and the lines under the totals count the failed checks and show the age of the oldest balance. The page of the account names the reason only if Voyager knows it: no connection, too many requests, no answer in time or no such NEAR account. The reason isn't saved. Leaving or reloading the page ends its checks, and that doesn't count as a failure.

An answer is ignored if the account was removed in the meantime. If another tab saved a newer balance, that one stays and the page says so. A saved time that is still to come, because the clock of the computer was wrong, doesn't make a balance newer.

The list of transactions is about one address. An amount is what the transaction did to the balance of that address, so change that went to another address of the same wallet counts as sent. Senders and recipients aren't shown, because change would make them misleading, and because lookalike addresses would get onto the page. Days and times are in UTC. Confirmations are counted from the latest block at the time of loading. If older transactions or a refresh can't be loaded, the list stays and the page says so. An answer for an account that is gone or for an older request is ignored.

**Open on blockstream.info** is the only link that leaves the page. It opens a new tab, without a referrer. The service then sees which transaction you look at.

NEAR works with named accounts only, such as `alice.near`. A 64-character account ID can't be told apart from a private key, so it is cleared from the field.

Balance files are read in the browser and aren't uploaded. They contain no address and nothing proves their origin, so the page shows the time they report and says that they aren't verified. If a file is older than the balance an account has, Voyager shows both with their dates and asks which one to keep. It also asks before a file dated more than a day in the future replaces a balance with a real date. A date in the future is named wherever the file is shown and left out of the age under the totals. The answer to a check that is still on its way then replaces the file, unless you chose the file in that question.

## Headers a host must set

The policy in `index.html` allows scripts and styles from the site itself, requests to the seven services above, and no forms, frames or plugins. A page can't set all of its protection itself. Serve it over HTTPS on an origin of its own, because everything on the same origin can read the saved accounts, and send these headers with every file:

```
Content-Security-Policy: frame-ancestors 'none'
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
Strict-Transport-Security: max-age=31536000
Cross-Origin-Opener-Policy: same-origin
Permissions-Policy: camera=(), geolocation=(), microphone=(), payment=(), usb=()
```

`frame-ancestors` stops other sites from showing Voyager in a frame and has no effect inside the page itself. Serve `.wasm` as `application/wasm` and `.js` as `text/javascript`. Send `Cache-Control: no-cache` too. The file names stay the same between versions, and a new `voyager.js` doesn't fit an old `voyager_bg.wasm`. The host sees the IP address of every visitor and can replace the app, so choose it like a part of the app.

## Check a change

```sh
cargo test --frozen -p voyager-web
cargo clippy --frozen -p voyager-web --all-targets --no-deps -- -D warnings
scripts/sast-web.sh
scripts/web-build.sh
python3 scripts/check-site-scripts.py
python3 scripts/web-smoke.py
```

The tests use made-up answers and never the network. One of them compares the services in the page's policy with the ones in the shared code, so changing a provider means changing both. Another compares the classes in the pages with the style sheet.

[The smoke test](../scripts/web-smoke.py) opens the built site in Chrome, with the headers above and made-up accounts. It needs Linux with `google-chrome`, a `chromedriver` of the same version and `openssl`, which GitHub's `ubuntu-24.04` runners have. It starts on the first page with an offline wallet, sees that nothing is asked, switches it online, keeps a second wallet apart from it and switches back. It adds two accounts with the same name and network, tries to add one of them again, receives with each, gives one of them a balance file and checks the other. Then it loads the transactions of a Bitcoin account. A server on the same computer stands in for the providers of Base and Bitcoin, and all other names lead nowhere. The test fails if anything is sent before the question is confirmed, if a provider is asked about the wrong address, if any other host is asked, if a transaction is saved, or if the browser reports an error. CI runs it after every build.

It covers a short path in one browser. After a change to `browser`, the policy or the style sheet, open the built page too, watch the console and the network, and try it with a keyboard and on a phone.

## Not built

- creating a wallet, signing, sending
- transactions of other networks than Bitcoin, or of several addresses together
- prices for your own accounts, and any coin besides ETH, USDC, BTC, SOL, NEAR, XMR and POL
- balances of Solana and Monero without a file
- moving an account from one wallet to another
- encryption of the saved accounts, sync between browsers, export and import
- working without a connection after the page was closed, installation as an app
- a second source to compare a balance with
