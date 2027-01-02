# Security reporting

Voyager Wallet is a prototype. No release has been approved for holding, receiving, or sending funds. Keep recovery phrases, private keys, and credentials out of the application.

Report issues that could harm users through [GitHub private vulnerability reporting](https://github.com/RavenRidgeINC/Voyager-Wallet/security/advisories/new). Include the Git revision, affected component, expected behavior, and what you observed using synthetic data. Keep sensitive details out of public issues and pull requests.

Use a local environment and test data. The public code review does not establish that real funds are safe. External services and accounts that belong to other people are outside the scope of this review.

See the [OWASP control map](docs/controls.md) for implemented safeguards and outstanding release requirements.

See the [static and dynamic security checks](docs/controls.md#static-and-dynamic-security-checks) for scope, local commands and limitations.

## Current controls

- The GPUI desktop opens in offline demo mode. Live reads require a new confirmation for each request. Imported snapshots cannot start live requests. There is no local dashboard listener.
- The Rust transport uses HTTPS for fixed public destinations with a timeout and a bounded response. Redirects and proxy inheritance are disabled. One provider cannot independently establish consensus.
- Monero accepts only the configured owner-only login file and a fixed local RPC endpoint. Use a dedicated restricted wallet. The local machine, wallet and RPC remain trusted. Never put the login itself in environment variables or command arguments.
- The web app sends nothing until the person chooses to check an account, and names the provider first. Each wallet is offline or online, and offline is the default. Every request passes one rule that reads the saved setting again, so an offline wallet causes none. A Content Security Policy limits scripts to the site itself and requests to seven fixed providers. CI checks [which scripts](docs/controls.md#javascript) the built site contains. Accounts and their last balances are kept in the browser's local storage. Transactions are not saved. Anyone with access to that browser profile, and any script served from the same origin, can read them. Host the app on its own origin with the headers in [its guide](docs/web.md).
- Pasted addresses are checked against each network's built-in checksum where it has one. Text that looks like a recovery phrase or private key is cleared. That check is a guess and will miss some.
- The Android preview checks OS randomness at startup and stops on errors. This tests availability only. Android has no Internet permission. The persisted Android watch list is encrypted with an app-specific Android Keystore key and excluded from backups. Files chosen through the system picker remain under their provider’s control. Browser storage is unencrypted.
- [CI](.github/workflows/test.yml) checks tracked source paths, fetches the exact public revision without credentials and executes native build commands. File names alone cannot rule out embedded code. Review changes to the checks themselves.

## Recommendations before a release with custody

Android has a [preview build and APK signing procedure](docs/android.md). CI uses a disposable identity. Voyager has no production release key, wallet signer or authorized release for real funds.

1. **Source changes.** Protect the main branch and release tags. Require CI checks and review by someone other than the author. When there are enough maintainers, require two independent reviewers for changes to signers, updates, dependencies, and release workflows. Dismiss stale approvals after material changes. Keep release credentials out of pull request jobs.
2. **Dependencies.** Review source, licenses, ownership changes, transitive dependencies, build scripts, and native code. For Rust, commit `Cargo.lock`, use [locked builds](https://doc.rust-lang.org/cargo/commands/cargo-build.html#option-cargo-build---locked), fetch dependencies separately from offline builds, and review changes to features, procedural macros, and `build.rs`. Generate a software bill of materials (SBOM) for each release. Review updates before applying them.
3. **Authorization and entropy.** Prefer an external signer with a trusted confirmation screen. Keep network data separate from the signer process and restrict its network access. If local wallet generation is needed, use a maintained library backed by the operating system's cryptographic random source, such as [getrandom](https://docs.rs/getrandom/latest/getrandom/). Stop if the source is unavailable or fails. Never substitute a homemade fallback, the time, device identifiers, or test data. Verify recovery using public test vectors and isolated release builds. Obtain an independent cryptography review before use with real funds.
4. **Build and distribution.** Build an approved revision on a clean runner. Compare the results of two independent builds before signing. Separate build and release permissions, sign the manifest, and publish hashes, the SBOM, and build attestations. Verify the provenance, commit, workflow, and hash before installing or updating. Attestations identify how an artifact was built. The source still requires review. Follow [SLSA](https://slsa.dev/spec/v1.2/build-track-basics) and review [GitHub's build attestation documentation](https://docs.github.com/en/actions/concepts/security/artifact-attestations).
5. **Incident response.** Define how to stop distribution, revoke release credentials, notify users, and recover to a supported, trusted build. Resolve critical findings before publishing a release.
