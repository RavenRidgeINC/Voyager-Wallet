# Voyager for Android

The preview runs on Android 9 (API 28) or later on ARM64 and x86-64. Its package ID is `com.ravenridge.voyager.preview`. It keeps public addresses and balances you add. It cannot create keys, import a seed, look up a balance or sign a transaction.

The app has no Internet permission, so it cannot check a balance itself. A balance comes from a file that `voyager snapshot` writes on a computer. The app says so on the pages where someone would look for a refresh.

## Try the interface

Use synthetic data. The app opens on your accounts. **Try the sample wallet** on the first screen and below the list leads to the sample wallet. **My accounts** or the system's back leads out of it.

1. Select **Add account** and paste `0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed`, a test address from [ERC-55](https://eips.ethereum.org/EIPS/eip-55). The address works on Ethereum, Base, Arbitrum, Optimism and Polygon, so the app asks which one. Change one letter's case. The app says **Check the address. It may be mistyped or cut off.** Paste eight or more words. The field is cleared and stays closed until you select it again. NEAR works with names that end in `.near` or `.tg` only, because a 64-character account ID cannot be told apart from a private key and is cleared.
2. Add the address on Ethereum, then paste it again. Ethereum now says **Already added** and cannot be chosen. If it is in another wallet, it names that wallet too. The same address on another network is a separate account. Once it is on all five, the app says so and adds nothing.
3. Return to the list, select **Balance file** and choose a local UTF-8 JSON or text file of at most 4,096 bytes. This synthetic Bitcoin example represents one satoshi.

   ```json
   {"version":1,"chain":"bitcoin","observed_at":1700000000,"balances":[{"symbol":"BTC","amount":"0.00000001"}]}
   ```

   Expect **Bitcoin balance**, **0.00000001 BTC** and **14 Nov 2023 at 22:13 UTC**. The file supplies the time and has no address. Add it as a new account. With a Bitcoin account already saved, the app also offers to update that one. Nothing in the file says whose balance it is, so a file opened from an account's own page is only used after **Use it for** that account.
4. Try an invalid file, a 4,097-byte file and, from an account's own page, a file for another network. Each shows an error and changes nothing. Then open a file that is older than the balance an account already has. The app shows both with their dates and asks which one to keep. It also asks before a file whose date is in the future replaces a balance with a real date.
5. The total adds up each coin exactly, says how many accounts it includes and gives the date of the oldest balance, leaving out dates in the future. An account without a balance is left out and never counted as zero. **Coins** lists the coins, and each one opens to show the accounts it is in. An account with none of a coin is only listed if no account has any. A coin nobody has is only listed if there is nothing else. With accounts on several networks, the list can be limited to one. The total above it still covers all of them.
6. Select **Receive** and one of the accounts with an address. The app shows its QR code and full address and can copy it.
7. Select the name on an account's page to go straight to another account. Where you choose an account, each has its name, its network and its address, shortened so that no other address in the wallet looks the same. An account without an address has a number instead, such as **Account 7**, which is never given to another account.
8. Select the wallet name above the totals (or on an empty wallet) to open **Wallets**. You can switch wallets, create a new one, or open **Wallet settings** to rename or remove the open wallet. Each wallet shows only its own accounts, totals, network filter, and coin list. Switching clears any open sheet, filter, opened coin, or typed text. The only wallet cannot be removed. An address can still be added only once per network across all wallets.
9. Select **Hide amounts** and confirm that the balances also disappear from the accessibility tree. They stay hidden after a restart by the system. The sample wallet has a setting of its own and starts with amounts shown. If they are hidden there, **Send** asks before it shows them again.
10. Rotate the phone or let Android close the app in the background. The open wallet, the open page, the open sheet and typed text return. Text that was cleared as a possible secret is never saved.
11. In the sample wallet, select **Send**. This is a fee calculator with made-up accounts, amounts and prices. Nothing is signed or sent. **Lookalike** fills in an address that resembles the example address. The review stays closed until you confirm that exact address. The [native review](native-review.md) checks it again and shows balance changes, including the fee asset.

## Stored accounts

Names, networks, public addresses and the last balance of each account are encrypted in `accounts.v2` (version 2) in the app's private [no-backup directory](https://developer.android.com/reference/android/content/Context#getNoBackupFilesDir()). The app holds up to 20 wallets and up to 100 accounts across all wallets together. It also remembers which wallet was open last. Version 1 files (encrypted `accounts.v2` or older plain `accounts.json`) move into a single wallet named **My wallet** with all names, numbers, balances and times intact. A balance stays with its account until another file replaces it or you remove the account. If that file is older, the app asks first. A date more than a day ahead of the phone's clock is in the future. The app says so next to the balance and never treats that file as the newer one. The activity sets [FLAG_SECURE](https://developer.android.com/security/fraud-prevention/activities) before rendering to request screenshot and non-secure display protection. Test screenshots, screen sharing and the recent-apps view on each supported device. This does not protect clipboard copies or prevent someone from photographing the screen.

Each account also has a number, shared across all wallets, and the file holds the highest one given so far. Accounts saved by an earlier version get theirs when the file is first read. **Forget everything** deletes all wallets and starts again at 1.

The app writes a temporary file, syncs it and renames it over the old one. It shows a change only after it was saved. Each read treats the file as untrusted. The shared Rust rules check every address and balance again, and the app limits the size, wallet count, account count and names of wallets and accounts and refuses an ID or number that is used twice. The same checks run before anything is saved. If a check fails while reading, the app says that the accounts cannot be read, leaves the file unchanged and offers to try again or forget it.

**Remove account** deletes one account. **Remove wallet** deletes the open wallet and its accounts. **Forget everything** deletes all wallets and the file. All three ask first. Clearing the app's storage in Android settings or uninstalling the app also deletes it. None of this moves money.

## Implementation

The [Compose interface](../android/app/src/main/java/com/ravenridge/voyager/WalletApp.kt) reads a user-selected content URI on an I/O dispatcher. The application requests local files and retains no file access grant. A provider may return arbitrary data or never answer. After 15 seconds the app stops waiting and ignores what comes later. The [JNI layer](../crates/android-jni/src/lib.rs) checks the envelope, timestamp and exact decimal strings using the shared Rust rules. It also checks addresses and calculates sums, fees and QR codes. An accepted snapshot does not authenticate the provider, account, freshness or ownership.

Other apps can start this one, but nothing they send along is used. What Android keeps while the app is closed is limited in size when it comes back, and a balance in it is checked like a file.

When a page opens, the blue header moves to its new height and the large planet in its corner becomes the planet of the account, or leaves. Rows make room for what is added or opened, and sheets fade in. Only the one for a balance file comes up from below. The system setting **Remove animations** turns all of this off.

Address and amount fields ask the keyboard not to learn or suggest text. A keyboard may ignore that. **Copy** puts the address on the system clipboard.

[Look.kt](../android/app/src/main/java/com/ravenridge/voyager/Look.kt) holds the colors, type, sizes and the pieces every page is made of. [Planet.kt](../android/app/src/main/java/com/ravenridge/voyager/Planet.kt) draws what the shared Rust code engraves. [Sheet.kt](../android/app/src/main/java/com/ravenridge/voyager/Sheet.kt) is the bottom sheet. [Motion.kt](../android/app/src/main/java/com/ravenridge/voyager/Motion.kt) holds the clock that all movements share and how long each takes. [Travel.kt](../android/app/src/main/java/com/ravenridge/voyager/Travel.kt) is the change from one page to another, with the distances only that needs. The typeface is Schibsted Grotesk under the [SIL Open Font License 1.1](../android/licenses/schibsted-grotesk-OFL.txt).

## Tests of the screens

The [app tests](../android/app/src/test/java/com/ravenridge/voyager/WalletAppTest.kt) use the real screens and the real Rust library on the JVM through [Robolectric](https://robolectric.org/), with made-up accounts. They check that the app opens, that two accounts of one name each lead to their own address, that a balance file goes to the chosen account only and that an account with none of a coin is not one of its holders. They also add one address on each of the five networks it works on, try to add it again, leave the address field with the Tab key and compare an exact sum of POL. A test fails if anything in it opens a network connection through a Java socket. The [storage tests](../android/app/src/test/java/com/ravenridge/voyager/AccountStoreTest.kt) cover the numbers of accounts. CI runs both on Android 16 in the job **Android app**. They don't replace trying the app on a phone.

To run them, prepare the tools as described [below](#rebuild-from-a-commit), without the NDK and the Android targets for Rust. Then build the JNI library for your computer and start the tests.

```bash
cargo fetch --locked --target x86_64-unknown-linux-gnu
cargo build --frozen -p voyager-android-jni
"$GRADLE" -p android --no-daemon --dependency-verification strict :app:testDebugUnitTest -x :app:buildRust
```

Gradle downloads the Android system Robolectric needs, checks it like every other dependency and hands it over. Robolectric itself downloads nothing. None of these dependencies are part of the release build.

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

For independent verification, another builder must check out the same commit, provision their own tools and caches, and report the commit and unsigned SHA-256 through an authenticated channel. Compare that result with the local digest before signing. A match on one runner alone cannot rule out compromised build tools. Android SDK packages are selected by version. The [Gradle verification metadata](../android/gradle/verification-metadata.xml) pins the release and test graphs by SHA-256, including build plugins. The initial hashes were generated from downloaded artifacts. Check source provenance and review new hashes independently before accepting dependency updates. Never regenerate them to bypass a CI failure.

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

## Watch list protection

[AccountProtection](../android/app/src/main/java/com/ravenridge/voyager/AccountProtection.kt) uses Android Keystore to generate an app-specific AES-256 key for the local watch list. Each save uses AES-GCM with a new provider-generated 12-byte IV, a 128-bit tag and a versioned header as authenticated data. The file contains that header, IV and authenticated ciphertext. It has no wallet key. The app never requests the raw encryption key. [Android Keystore](https://developer.android.com/privacy-and-security/keystore) support and hardware isolation depend on the device.

The original preview wrote plaintext JSON. On upgrade, [AccountStore](../android/app/src/main/java/com/ravenridge/voyager/AccountStore.kt) validates the old file, seals and verifies the contents, writes only encrypted bytes to the temporary file, and atomically replaces the destination before deleting the legacy copy. When both exist, the encrypted file takes precedence. An unreadable ciphertext or unavailable key stops loading and editing. No automatic reset or plaintext fallback is attempted on authentication failure. **Forget everything** removes both formats, temporary files and the encryption key. Keep independent records of public addresses. Loss of the key can require re-adding the accounts.

The scope is narrower than [Meteor's documented unlock and account protection](https://github.com/Meteor-Wallet/meteor-public/blob/2c70bf5aa07fcada1e31690df6d3b52467089f29/meteor-v2/SECURITY-PUBLIC.md). Voyager protects the saved watch list. There is no biometric or password unlock requirement. The app can decrypt the file while running. Device compromise, rollback to an earlier encrypted file, remnants of previously deleted plaintext, clipboard contents, exported files and browser storage are outside this protection. See [OWASP cryptographic storage](https://cheatsheetseries.owasp.org/cheatsheets/Cryptographic_Storage_Cheat_Sheet.html).

JVM tests use a test-only AES provider to exercise migration, key loss, authentication failures, fresh ciphertext and deletion. For a device check, use synthetic data on a fresh installation. Add an account, stop the app, reopen it, confirm the account survived, then forget everything and check again after restart. Repeat on each supported hardware family before making any hardware-backed claim.
