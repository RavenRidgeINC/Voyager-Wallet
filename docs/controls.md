# Engineering controls and release limits

This is a development prototype. The following mapping covers selected controls from the OWASP Cheat Sheet Series. It does not establish compliance, prove the absence of backdoors, or authorize custody or production releases.

## Review map

| OWASP guidance | Current evidence | Limit or remaining release gate |
| --- | --- | --- |
| [CI/CD security](https://cheatsheetseries.owasp.org/cheatsheets/CI_CD_Security_Cheat_Sheet.html) | [Workflow](../.github/workflows/test.yml) runs on pull requests and pushes to main with read-only repository contents, full action SHAs, no persisted checkout credentials, no deployment credentials and no publishing job. | Required checks and approvals are hosting controls. Verify them against the live repository settings. A green job alone cannot prove that a change was reviewed. |
| [Software supply chain security](https://cheatsheetseries.owasp.org/cheatsheets/Software_Supply_Chain_Security_Cheat_Sheet.html) | Committed Cargo lockfile, pinned compiler, checksummed registry sources, separate fetch, frozen builds, a [dependency inventory](../scripts/inventory.py), [weekly update proposals](../.github/dependabot.yml), and no npm installation. | Review build scripts, procedural macros, transitive dependencies, publisher changes, and updates. Frozen Cargo prevents resolution changes and registry access by Cargo. It is not a system-wide network sandbox. |
| [Secure code review](https://cheatsheetseries.owasp.org/cheatsheets/Secure_Code_Review_Cheat_Sheet.html) | [PR checklist](../.github/pull_request_template.md), validation tests, formatting, warnings denied for first-party Clippy checks, and unsafe Rust forbidden in both first-party crates. | Inspect changes to workflow permissions, lockfiles, signing boundaries and untrusted inputs. These lints do not govern third-party unsafe code or prove memory safety across JNI. |
| [Input validation](https://cheatsheetseries.owasp.org/cheatsheets/Input_Validation_Cheat_Sheet.html) | [Snapshot decoder](../crates/desktop/src/snapshot.rs) limits input to 4 KiB and rejects unknown fields. The [core](../crates/wallet-core/src/lib.rs) checks chain, token order, precision, integer limits and XMR relationships. | An imported value may be stale or incorrect. The renderer cannot authenticate the provider or prove ownership. |
| [Cryptographic storage](https://cheatsheetseries.owasp.org/cheatsheets/Cryptographic_Storage_Cheat_Sheet.html) and [secrets management](https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html) | No wallet seed or signing API. OS-backed random session tokens fail closed on RNG errors. The optional Monero login remains local. [Tests](../dashboard.test.mjs) exercise failure handling. | Tests do not measure entropy. Any proposed key generation requires separate design, vetted libraries, recovery verification and independent review. |
| [Logging](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html) | Snapshots omit addresses and login material. CLI errors do not relay provider bodies. CI uses fixtures. | CLI arguments and terminal history can expose addresses. Keep session URLs, account data and private RPC files out of issues, logs and artifacts. |

## Verify a change

1. Require an independent approval on the current revision and all three current checks. Review the changes to the workflow and its inputs together. Check that the intended base is up to date. Do not accept a workflow change that removes a gate without an explicit replacement.
2. Compare the Cargo graph and action revisions with the prior reviewed commit. Run the commands in the README. The inventory includes resolved Linux Cargo packages, including build dependencies. Library hashes are crate archive hashes. OS packages, browser, JavaScript runtime, compiler and final executable are outside the inventory. The accompanying checksum identifies the CI debug build only.
3. For a release, stop until independent reproducible builds, signing with segregated credentials, verified build provenance, update verification, rollback procedures and a release review are in place. The CI run only uploads an inventory and checksum file and retains them for seven days. No application binary is published.
4. Report sensitive problems through [private reporting](../SECURITY.md). Suspend distribution if the integrity of a release cannot be established.

## Android design proposal

Use Kotlin and [Jetpack Compose](https://developer.android.com/compose) for the native interface. Share the dependency-free Rust balance rules. Keep GPUI on desktop. Use a narrow [JNI boundary](https://developer.android.com/ndk/guides/jni-tips) for structured balance data, preserving exact amounts as strings. Confirm account, chain, timestamp, and data source on screen before adding transaction features.

For sensitive local settings, evaluate [Android Keystore](https://developer.android.com/privacy-and-security/keystore) and check the available protection level on each supported device. Hardware backing varies. Avoid storing wallet seeds and keep any future signer separate. The current Android checks only compile the Rust library for ARM64 and x86-64. There is no JNI binding, APK, or device test yet.
