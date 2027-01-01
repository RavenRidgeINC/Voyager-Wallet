# Native transaction review

Voyager can show how a proposed transfer would change a sample account, including a second asset used to pay fees. A review never authorizes anything. It uses fixed demo fees and made-up balances. It cannot detect contract execution, internal transfers, token taxes, changes in network fees or a malicious provider. No private key, transaction builder, signature or broadcast is involved.

## Try it offline

In the Linux desktop demo, select Ethereum and USDC. Enter the example recipient below and an amount of 10.25. Choose **Review**. Leave the recipient blank for the older fee calculator. On Android, open **Try the sample wallet**, **Send**, **Example**, enter an amount and choose **Review**. Use the same test data throughout.

From a checkout with the locked dependencies available, run this example.

```sh
cargo build --frozen -p voyager-live
target/debug/voyager review ethereum main <<'JSON'
{"kind":"transfer","network":"ethereum","account":"main","recipient":"0x0000000000000000000000000000000000000b0b","asset":"USDC","amount":"10.25"}
JSON
```

The USDC balance falls from 1240.75 to 1230.5. The ETH balance falls from 1.245 to 1.24374 after a 0.00126 ETH sample fee. The CLI returns JSON on success. A rejected input produces a diagnostic on stderr and an unsuccessful exit status. Do not paste secrets into addresses, files or commands.

| Network | Sample account | Assets | Review rule |
| --- | --- | --- | --- |
| ethereum | main | ETH, USDC | Token fees come from Ethereum ETH |
| base | spending | ETH, USDC | The sample lacks enough ETH for the USDC fee |
| bitcoin | savings | BTC | Mainnet address and fixed demo fee, no UTXO selection |
| solana | trading | SOL | Address format only, no program execution |
| near | travel | NEAR | Explicit named recipient, no storage reserve estimate |
| monero | monero | XMR | Total and unlocked change together. The sample has no source address to compare |

Arbitrum, Optimism and Polygon have no sample account, so a transfer there cannot be reviewed yet.

## What crosses each boundary

* The [Rust core](../crates/wallet-core/src/preview.rs) computes balances in integer units. [Formats](../crates/formats/src/address.rs) checks the selected network and address. The [native review library](../crates/review/src/lib.rs) ties the sample sender to that network, rejects matching or similar sender addresses where known, and shows the complete destination. It never reads a provider, account file or key store.
* GPUI drops results after edits and network changes. Android resolves a sample account, rechecks the recipient and any required lookalike acknowledgement after restoration, and submits the fields to the same Rust policy through JNI. The app requests secure window handling before drawing content. A compromised device can still observe data.
* The [CLI importer](../crates/review/src/request.rs) accepts one JSON object of at most 4096 bytes on stdin. The local network and account arguments establish the review context independently of the request. Duplicate fields, extra actions, unknown fields and unsupported methods fail closed. A valid request can still describe an unintended payment. Inspect the full recipient every time.
* The web app can read public balances and run its isolated sample calculator. It has no native review, signing or submission interface. The WASM graph check and a target guard exclude the native review library. Existing browser storage of public addresses and balances remains unencrypted. No new browser permissions or script dependencies are needed.

### Other input profiles

These are restricted Voyager JSON profiles for inspection. They cannot be submitted to a network. The fields use integer amounts in the indicated native units. Values must fit the sample account. Amounts above the arithmetic range fail closed.

```sh
target/debug/voyager review near travel <<'JSON'
{"kind":"near","network_id":"mainnet","signer_id":"sample-voyager.near","receiver_id":"sample-friend.near","actions":[{"Transfer":{"deposit":"1"}}]}
JSON
target/debug/voyager review ethereum main <<'JSON'
{"kind":"evm","chain_id":1,"from":"0x00000000000000000000000000000000000a11ce","to":"0x0000000000000000000000000000000000000b0b","value":"0x1","data":"0x"}
JSON
```

* NEAR accepts a single transfer with a positive decimal yoctoNEAR deposit. It declines batches, access-key changes and function calls. No dApp session or delegated permission is created.
* Ethereum and Base accept a positive hexadecimal wei value with empty calldata or zero ETH and a standard USDC transfer to the selected network's pinned token contract. The latter decodes the recipient and six-decimal amount from two ABI words. Token approvals, unknown methods, extra bytes and invalid address padding are rejected. Empty calldata cannot establish whether the destination executes code. The review cannot predict the outcome of execution.
* The generic transfer profile takes a human-readable amount, never opaque transaction bytes. All three profiles produce display data only. A successful display cannot be reused to bypass a future signing decision.

## Reference evidence and limits

On 2026-12-30 we checked four pinned public files from three projects. Brave provided discovery through the research helper. We used Git blobs and primary documentation to check the behavior. REA inventoried those four files offline. The source observations have high confidence for the identified revisions. They establish no shipped binary identity, runtime guarantees or security equivalence. No third-party wallet code was incorporated.

| Source and observed behavior | Voyager decision | Remaining verification |
| --- | --- | --- |
| [Rabby SignTx](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/src/ui/views/Approval/components/SignTx.tsx#L1329-L1476) requests pre-execution and applies simulated balance changes. | Show both token and fee deltas. Reject unsupported calls and approvals. | Compare an independently decoded transaction with execution traces on a controlled test chain before claiming simulation. |
| [Cake WalletBase](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_core/lib/wallet_base.dart#L90-L108) defines transaction and fee operations. [Cake confirmation](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/lib/new-ui/widgets/send_page/send_confirm_sheet.dart#L207-L383) distinguishes an estimate from transaction data and shows recipients. | Share one review structure across the native apps. Label every fee as an example. | Actual transaction construction, chain fees, spendability and recovery still need independent implementations and test vectors. |
| [Meteor SDK](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/packages/meteor-sdk-v1/src/MeteorWallet.ts#L444-L476) carries account and network context. Its [access-key logic](https://github.com/Meteor-Wallet/meteor_wallet_sdk/blob/bdff5b6cb4b0acd0c2b437d0301fd47483042ef9/packages/meteor-sdk-v1/src/MeteorWallet.ts#L852-L890) checks receiver and method restrictions. | Bind the review to the selected account and network. The narrower NEAR importer declines every function call. | Before any dApp integration, test origin, receiver, method, allowance, expiry and revocation. |

REA source inventory root SHA-256 was `c5aabaa4ea9ac9ff0ea9912ccb67b1b15e2c335f363dd97652fff830b84076bd`. These SHA-256 values identify the original Git blobs by content, in table order.

```text
c26a0b15c16b6b15ce629a074978928078bc46165e04c35f1875bf560094ea69  SignTx.tsx
b6aeeb66b35216c0aed7cb958d0ebe0143e87f9550bcc1a04e573944d91bcfcc  wallet_base.dart
2723356a19a011e1c85271f9e164604c366140053ef5ef582b48662662fe84e6  send_confirm_sheet.dart
3a6a16c7df1fa22eecf3ba5b75efba51566a6c2a65d073c6685d5eec94f609e7  MeteorWallet.ts
```

The [ERC-20 specification](https://eips.ethereum.org/EIPS/eip-20), [ABI encoding](https://docs.soliditylang.org/en/latest/abi-spec.html), [Circle contract registry](https://developers.circle.com/stablecoins/usdc-contract-addresses) and [NEAR key documentation](https://docs.near.org/protocol/access-keys) define the relevant semantics. Recheck contract addresses before changing supported networks.

## Custody remains separate

[OWASP transaction authorization](https://cheatsheetseries.owasp.org/cheatsheets/Transaction_Authorization_Cheat_Sheet.html) requires the user to identify significant transaction data. A review of sample fields alone cannot satisfy a production authorization requirement. A future external signer must independently decode the exact unsigned bytes, display the network, account, recipient, assets, authority changes and fee bounds, and refuse changed, expired or replayed requests. A trusted confirmation must be bound to those bytes and consumed once. A different signer, UI or server must never be able to convert this report into a signature. Keep the signer outside the network client and browser. See the [release requirements](../SECURITY.md).
