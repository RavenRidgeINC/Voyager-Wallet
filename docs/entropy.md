# Native recovery entropy

The isolated [voyager-seed](../crates/seed/src/lib.rs) library creates an English BIP39 mnemonic in memory. No app links the generator. There is no backup screen, seed import, recovery, derivation, signing or key storage feature. Never use this prototype for real funds.

## Reference evidence

The 2026-12-30 source review covered the following generation paths. A library default applies to the specific call site and revision. Product releases, imports and other chains can differ.

| Reference | Evidence | Decision |
| --- | --- | --- |
| Rabby extension | [Keyring](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/src/background/service/keyring/index.ts#L373-L381) passes the English word list without a strength override. The [pinned dependency](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/package.json#L94) uses [128 bits by default](https://github.com/paulmillr/scure-bip39/blob/1.2.1/src/index.ts#L30-L42). | Explicit 12-word mode for that BIP39 format. |
| Cake Bitcoin | The [wallet service](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_bitcoin/lib/bitcoin_wallet_service.dart#L49-L60) selects 256 bits for 24 words or 128 bits otherwise on the BIP39 branch. Its [adapter](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_bitcoin/lib/bitcoin_mnemonics_bip39.dart#L1-L10) calls a [pinned package](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/pubspec.lock#L225-L231) using [Random.secure](https://github.com/anicdh/bip39/blob/3633daa2026b98c523ae9a091322be2903f7a8ab/lib/src/bip39_base.dart#L38-L50). | Voyager defaults to 24 words. Cake also has a separate Electrum path. |
| Cake Monero | The [Monero wallet service](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_monero/lib/monero_wallet_service.dart#L124-L144) includes Polyseed. | No Polyseed, legacy Monero or Electrum compatibility claim. |
| Meteor | The [public account protection document](https://github.com/Meteor-Wallet/meteor-public/blob/2c70bf5aa07fcada1e31690df6d3b52467089f29/meteor-v2/SECURITY-PUBLIC.md#L1-L30) describes local key protection and unlock. | This document alone cannot establish the mnemonic generation algorithm. |

REA inventoried seven source and dependency files from the pinned repositories, with directory digest `d48b5fd20f9a9b881d6e2c8329913340193fda44f8304e4277978235a638c465`. The two upstream BIP39 dependency implementations were read separately. No vendor binary was run.

## Security boundary

* [BIP39](https://bips.dev/39/) assigns 16 bytes plus 4 checksum bits to 12 words and 32 bytes plus 8 checksum bits to 24 words. Checksum bits add no randomness. Length describes the input size. It cannot establish the quality of a particular OS or device.
* Each generation calls [getrandom](https://docs.rs/getrandom/latest/getrandom/) for fresh OS randomness. A read failure or a constant buffer stops generation. There is no clock, user gesture, browser, application PRNG or cached seed fallback. The constant-buffer check catches only a simple failure. The Android startup probe is discarded and never reused.
* The maintained [rust-bip39](https://docs.rs/bip39/3.0.0/bip39/struct.Mnemonic.html) library handles word mapping and checksum with default features off. The source buffer and mnemonic indices use zeroization on drop. This cannot guarantee erasure of compiler copies, library temporaries, screenshots or words copied by future callers. The wrapper provides no formatting, serialization, raw entropy or import API.
* The Linux inventory rejects dependencies on the seed library and direct BIP39 use outside it. The resolved WASM graph excludes both. CI compiles the isolated crate for the two Android targets. The Android watch-list key serves only local account encryption.
* Run `cargo test --frozen -p voyager-seed` for [published English vectors](https://github.com/trezor/python-mnemonic/blob/master/vectors.json), failure injection and an OS smoke test that discards its result without printing words. The public zero vectors test encoding directly. The production generator rejects constant input.

Before exposing any backup flow, independently review the isolated signer, trusted display and recovery process. Verify passphrase normalization, network-specific derivation paths, address formats and clean-device recovery using public fixtures on every supported platform. Equal word counts alone do not guarantee equal accounts.
