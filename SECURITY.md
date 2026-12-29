# Security reporting

Voyager Wallet is a prototype. No release has been approved for holding, receiving, or sending funds. Keep recovery phrases, private keys, and credentials out of the application.

Report issues that could harm users through [GitHub private vulnerability reporting](https://github.com/RavenRidgeINC/Voyager-Wallet/security/advisories/new). Include the Git revision, affected component, expected behavior, and what you observed using synthetic data. Keep sensitive details out of public issues and pull requests.

Use a local environment and test data. The public code review does not establish that real funds are safe. External services and accounts that belong to other people are outside the scope of this review.

See the [OWASP control map](docs/controls.md) for implemented safeguards and outstanding release requirements.

## Current controls

- The browser demo runs offline. The live dashboard runs on a Node server bound to IPv4 loopback and exposes balance lookups only. Open the session link on a trusted device. Keep the terminal out of recordings and the link out of chat. Use a trusted browser.
- The session token uses 32 bytes of system randomness through `node:crypto`. The server does not start if the random source fails or returns the wrong length. Tests exercise those failure paths. Entropy measurement is outside their scope, and the application does not generate wallet recovery phrases.
- The local process reads the Monero login only when the operator explicitly selects the login file. Use a dedicated, restricted RPC instance for balance lookups. The application trusts the local machine, operating system, Node, curl, browser, wallet RPC, and data providers. Network identity, lookup time, and values reported by a single provider cannot independently establish consensus.
- [CI](.github/workflows/test.yml) runs tests without installing npm packages, checks for common package manifests, uses read-only contents permissions, and pins Actions to full commit SHAs. The manifest check can miss third-party code. Anyone with permission to change the workflow can change these CI controls.

## Recommendations before a release with custody

Android has a [preview build and APK signing procedure](docs/android.md). CI uses a disposable identity. Voyager has no production release key, wallet signer or authorized release for real funds.

1. **Source changes.** Protect the main branch and release tags. Require CI checks and review by someone other than the author. When there are enough maintainers, require two independent reviewers for changes to signers, updates, dependencies, and release workflows. Dismiss stale approvals after material changes. Keep release credentials out of pull request jobs.
2. **Dependencies.** Review source, licenses, ownership changes, transitive dependencies, build scripts, and native code. For Rust, commit `Cargo.lock`, use [locked builds](https://doc.rust-lang.org/cargo/commands/cargo-build.html#option-cargo-build---locked), fetch dependencies separately from offline builds, and review changes to features, procedural macros, and `build.rs`. Generate a software bill of materials (SBOM) for each release. Review updates before applying them.
3. **Authorization and entropy.** Prefer an external signer with a trusted confirmation screen. Keep network data separate from the signer process and restrict its network access. If local wallet generation is needed, use a maintained library backed by the operating system's cryptographic random source, such as [getrandom](https://docs.rs/getrandom/latest/getrandom/). Stop if the source is unavailable or fails. Never substitute a homemade fallback, the time, device identifiers, or test data. Verify recovery using public test vectors and isolated release builds. Obtain an independent cryptography review before use with real funds.
4. **Build and distribution.** Build an approved revision on a clean runner. Compare the results of two independent builds before signing. Separate build and release permissions, sign the manifest, and publish hashes, the SBOM, and build attestations. Verify the provenance, commit, workflow, and hash before installing or updating. Attestations identify how an artifact was built. The source still requires review. Follow [SLSA](https://slsa.dev/spec/v1.2/build-track-basics) and review [GitHub's build attestation documentation](https://docs.github.com/en/actions/concepts/security/artifact-attestations).
5. **Incident response.** Define how to stop distribution, revoke release credentials, notify users, and recover to a supported, trusted build. Resolve critical findings before publishing a release.
