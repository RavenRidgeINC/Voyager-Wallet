# Voyager for Android

The preview runs on Android 9 (API 28) or later on ARM64 and x86-64. Its package ID is `com.ravenridge.voyager.preview`. It cannot create a wallet, import a seed, request a live balance or sign a transaction.

## Try the interface

Start with the six offline networks. Switch networks, hide amounts and confirm that the numeric amounts disappear from the accessibility tree. Select **Open snapshot** and choose a local UTF-8 JSON or text file of at most 4,096 bytes. This synthetic Bitcoin example represents one satoshi.

```json
{"version":1,"chain":"bitcoin","observed_at":1700000000,"balances":[{"symbol":"BTC","amount":"0.00000001"}]}
```

Expect **Imported snapshot**, **0.00000001 BTC** and **Nov 14, 2023, 22:13:20 UTC**. The file supplies the timestamp. Imported mode hides the demo networks. Try an invalid file and a 4,097-byte file. Each should show an error and keep the previous snapshot intact. **Return to demo** clears the import. The activity saves only the selected network and amount visibility from the portfolio state. Recreating it clears imported balances.

The [Compose UI](../android/app/src/main/java/com/ravenridge/voyager/MainActivity.kt) reads a user-selected content URI on an I/O dispatcher. The application requests local files, has no Internet permission and retains no file access grant. A provider may return arbitrary data. The [JNI layer](../crates/android-jni/src/lib.rs) checks the envelope, timestamp and exact decimal strings using the shared Rust rules. An accepted snapshot does not authenticate the provider, account, freshness or ownership.

## Backup policy

The manifest disables backups. [Legacy backup rules](../android/app/src/main/res/xml/backup_rules.xml) exclude app data on Android 9 through 11. [Android 12 and later rules](../android/app/src/main/res/xml/data_extraction_rules.xml) separately exclude cloud backup and device transfer. Android documents [manufacturer differences in transfer behavior](https://developer.android.com/identity/data/autobackup). Verify the policy on supported devices before relying on it for sensitive data.

## Rebuild from a commit

Use Linux x86-64, a clean checkout of a reviewed commit, rustup, the Android command-line tools, Bash, Git, curl, unzip, OpenSSL, binutils and the standard build tools. Set `ANDROID_HOME` to your Android SDK. Accept the SDK licenses on the build machine. The bootstrap script checks SHA-256 before unpacking Temurin 21.0.13.1+2 and Gradle 9.9.4.

```bash
export VOYAGER_TOOLS="$(mktemp -d)"
export GRADLE_USER_HOME="$VOYAGER_TOOLS/gradle-home"
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" 'platforms;android-36' 'build-tools;36.0.0' 'ndk;27.1.12297006'
rustup toolchain install 1.101.0 --profile minimal --target aarch64-linux-android,x86_64-linux-android
cargo fetch --locked --target aarch64-linux-android --target x86_64-linux-android
source scripts/android-tools.sh
scripts/android-reproduce.sh
out="target/android-evidence/$(git rev-parse HEAD)"
(cd "$out" && sha256sum --check SHA256SUMS)
```

The [rebuild script](../scripts/android-reproduce.sh) extracts the committed tree into two fresh paths. Uncommitted app changes are excluded. Each Gradle build invokes frozen Cargo for both ABIs. The second Gradle invocation runs offline. Both builds disable the Gradle build cache, check the package, permissions, native libraries and 16 KiB alignment, then compare the complete unsigned APKs byte for byte. Both use the same host, SDK and dependency caches. Offline dependency resolution does not isolate the host network.

For independent verification, another builder must check out the same commit, provision their own tools and caches, and report the commit and unsigned SHA-256 through an authenticated channel. Compare that result with the local digest before signing. A match on one runner alone cannot rule out compromised build tools. Android SDK packages are selected by version. The [Gradle verification metadata](../android/gradle/verification-metadata.xml) pins the release graph by SHA-256, including build plugins. The initial hashes were generated from downloaded artifacts. Check source provenance and review new hashes independently before accepting dependency updates. Never regenerate them to bypass a CI failure.

## Test signing

Run this only on a test machine with the environment above. It creates a temporary RSA-4096 identity, checks mismatched inputs, a wrong digest and a wrong certificate, verifies Android APK signatures v2 and v3, checks rejection of a modified copy and removes the test key on exit.

```bash
scripts/test-android-signing.sh "$out/unsigned.apk" "$out/rebuilt.apk" "$out/preview-test.apk"
"$ANDROID_HOME/build-tools/36.0.0/apksigner" verify --min-sdk-version 24 --verbose --print-certs "$out/preview-test.apk"
```

The lower verification floor exercises v2 as well as v3. The application still requires API 28. Every test run uses a different key. Remove a prior disposable preview on the test device before installing a new one. CI publishes no APK and has no production signing credentials.

## Separate signing procedure

The [signing script](../scripts/sign-android.sh) takes two distinct builds, an approved unsigned digest and a separately trusted certificate fingerprint. Use lowercase SHA-256 hex without separators. The PKCS12 keystore and password file must belong to the operator, be outside the checkout, and have mode 0400 or 0600. The alias must use the same password as the store. Use an isolated offline signer, reviewed tooling and a new destination in a private directory. Never execute scripts from an unreviewed submission on a signing host.

```bash
scripts/sign-android.sh "$first" "$independent" "$approved_sha256" "$keystore" "$alias" "$password_file" "$pinned_cert_sha256" "$new_apk"
```

The script checks a private copy of the input and the certificate before signing. It verifies the output signature, signer count, fingerprint and alignment before exposing the APK. Verify the fingerprint again against an independently authenticated identity before installation. Follow the [Android signing tool instructions](https://developer.android.com/tools/apksigner). Any change after signing requires fresh verification.

This applies the [GrapheneOS separation of building and signing](https://grapheneos.org/build#reproducible-builds) to one application. GrapheneOS signs an operating system and handles verified boot and updates. Voyager has no such platform role. A production release still requires a reviewed identity, offline key custody and recovery, independent rebuilds, authenticated release metadata, update and rollback testing, and independent approval. APK signing grants no wallet authority.

## Randomness boundary

The [native startup check](../crates/android-jni/src/lib.rs) asks [getrandom](https://docs.rs/getrandom/0.4.4/getrandom/) for 32 OS-generated bytes once per process. The bytes are discarded. A reported failure, including the [simulated partial fill](../crates/android-jni/src/tests.rs), blocks the UI. A successful call shows availability only. It cannot establish 256 bits of entropy or detect a compromised OS. Any future secret generation must make its own fresh request at the point of use, fail on error and undergo separate review.

The reference paths below are limited to BIP39 in specific source revisions. They do not establish the behavior of every network or a distributed binary.

- [Rabby's keyring](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/src/background/service/keyring/index.ts#L373-L375) calls [@scure/bip39 1.2.1](https://unpkg.com/@scure/bip39@1.2.1/index.js) with its 128-bit default. The [resolved hashes dependency](https://github.com/RabbyHub/Rabby/blob/5c27f47ebd47a2326e1fc96f73c17c1274846bdd/yarn.lock#L4358-L4361) uses [crypto.getRandomValues](https://unpkg.com/@noble/hashes@1.3.3/utils.js).
- Cake Wallet's [Bitcoin helper](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_bitcoin/lib/bitcoin_mnemonics_bip39.dart#L8) defaults to 128 bits. Its [Monero BIP39 helper](https://github.com/cake-tech/cake_wallet/blob/c9938ecd120fed9d0c67e0254abf378de90552e9/cw_monero/lib/bip39_seed.dart#L10) uses the default in the [locked Dart implementation](https://github.com/anicdh/bip39/blob/3633daa2026b98c523ae9a091322be2903f7a8ab/lib/src/bip39_base.dart#L40-L52), which requests random bytes through `Random.secure()`.
