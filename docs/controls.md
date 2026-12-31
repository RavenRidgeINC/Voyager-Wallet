# Engineering controls and release limits

This is a development prototype. The following mapping covers selected controls from the OWASP Cheat Sheet Series. It does not establish compliance, prove the absence of backdoors, or authorize custody or production releases.

## Review map

| OWASP guidance | Current evidence | Limit or remaining release gate |
| --- | --- | --- |
| [Transaction authorization](https://cheatsheetseries.owasp.org/cheatsheets/Transaction_Authorization_Cheat_Sheet.html) | [Native review](native-review.md) validates a selected network and account, shows the recipient and balance changes, and declines unsupported operations. | Review only. No signing, dApp authorization, live execution simulation or submission. |
| [CI/CD security](https://cheatsheetseries.owasp.org/cheatsheets/CI_CD_Security_Cheat_Sheet.html) | [Workflow](../.github/workflows/test.yml) runs on pull requests and pushes to main with read-only repository contents, an exact revision check, anonymous public checkout, no deployment credentials and no publishing job. | Required checks and approvals are hosting controls. Verify them against the live repository settings. A green job alone cannot prove that a change was reviewed. |
| [Software supply chain security](https://cheatsheetseries.owasp.org/cheatsheets/Software_Supply_Chain_Security_Cheat_Sheet.html) | Committed Cargo lockfile, pinned compiler, checksummed registry sources, separate fetch, frozen builds, a [dependency inventory](../scripts/inventory.py), [weekly update proposals](../.github/dependabot.yml), and a [native source guard](../scripts/check-native-source.sh). | Review build scripts, procedural macros, transitive dependencies, publisher changes, and updates. Frozen Cargo prevents resolution changes and registry access by Cargo. It is not a system-wide network sandbox. |
| [Secure code review](https://cheatsheetseries.owasp.org/cheatsheets/Secure_Code_Review_Cheat_Sheet.html) | [PR checklist](../.github/pull_request_template.md), validation tests, formatting, warnings denied for first-party Clippy checks, and unsafe Rust forbidden in the core, formats, drawing, live adapters and desktop. It is denied in the JNI crate, with narrow exceptions for exported symbol names, and in the web crate, where only generated bindings use it. | Inspect changes to workflow permissions, lockfiles, signing boundaries and untrusted inputs. These lints do not govern third-party unsafe code or prove memory safety across JNI. |
| [Input validation](https://cheatsheetseries.owasp.org/cheatsheets/Input_Validation_Cheat_Sheet.html) | The [desktop](../crates/desktop/src/snapshot.rs) and [shared](../crates/formats/src/snapshot.rs) snapshot decoders limit input to 4 KiB and reject unknown fields. The [address checks](../crates/formats/src/address.rs) verify network checksums. The web app and Android check saved accounts again each time they load them. The [core](../crates/wallet-core/src/lib.rs) checks chain, token order, precision, integer limits and XMR relationships. | An imported value may be stale or incorrect. The renderer cannot authenticate the provider or prove ownership. |
| [Cryptographic storage](https://cheatsheetseries.owasp.org/cheatsheets/Cryptographic_Storage_Cheat_Sheet.html) and [secrets management](https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html) | The applications exclude the [native recovery library](entropy.md) and have no transaction signing API. Android checks OS randomness once at startup and discards the sample. The optional Monero login remains local. [Tests](../crates/live/src/monero/tests.rs) exercise login file permissions and Digest handling. | Tests do not measure entropy. Any proposed key generation requires separate design, vetted libraries, recovery verification and independent review. |
| [Logging](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html) | Snapshots omit addresses and login material. CLI errors do not relay provider bodies. CI uses fixtures. | CLI arguments and terminal history can expose addresses. Keep account data and private RPC files out of issues, logs and artifacts. |

## Verify a change

1. Require an independent approval on the current revision and verify all seven jobs covering native source policy, Rust and GPUI, the web app, the Android app, Android rebuild and signing, SAST and DAST. Check which jobs GitHub actually enforces. Review the changes to the workflow and its inputs together. Check that the intended base is up to date. Do not accept a workflow change that removes a gate without an explicit replacement.
2. Compare the Cargo graph and workflow steps with the prior reviewed commit. Run the commands in the README. The inventory includes resolved Linux Cargo packages, including build dependencies. Library hashes are crate archive hashes. OS packages, compiler and final executable are outside the inventory. The accompanying checksum identifies the CI debug build only.
3. For a release, stop until independent reproducible builds, signing with segregated credentials, verified build provenance, update verification, rollback procedures and a release review are in place. Linux CI includes the inventory and checksums in the job summary. Android CI compares two APKs on one runner and tests a disposable signature. No application binary is published.
4. Report sensitive problems through [private reporting](../SECURITY.md). Suspend distribution if the integrity of a release cannot be established.

## Android preview

The [Compose interface](../android/app/src/main/java/com/ravenridge/voyager/) uses a [JNI bridge](../crates/android-jni/src/bridge.rs) for public balance data and OS randomness readiness. It has no Internet permission. The system picker requests a local file. A document provider still controls the bytes it returns. The app treats amounts and the reported date as unverified.

See the [Android verification procedure](android.md) for input limits, dependency checksums, signing policy and remaining release gates. Keep any future wallet signer separate from APK signing. The [watch list](android.md#watch-list-protection) uses an app-specific Android Keystore encryption key. Verify hardware isolation separately on each device family.

## Web app

The [web crate](../crates/web/) reuses the core, the address and snapshot checks and the public readers. It only watches accounts: recovery phrases, private keys, signing and sending stay out of the browser. The scripts it may run are listed under [JavaScript](#javascript).

Generated bindings, the browser, its extensions and the host that serves the files are trusted. The page cannot set every protection itself. See [the headers a host must send](web.md) before publishing it. No site is published from this repository. The dependency inventory lists the Linux graph. It leaves out the packages only the browser build uses, such as `web-sys` and `js-sys`, and `wasm-bindgen-cli`, which CI installs separately in the version from `Cargo.lock`.

## JavaScript

Voyager is written in Rust and Kotlin. The desktop, the CLI and the Android app contain no JavaScript and show no web pages. The web app is the one exception, because a browser can start WebAssembly only from a script. It may run exactly two:

1. the loader at the end of [index.html](../crates/web/static/index.html), which imports the generated file and starts it
2. `voyager.js`, the bindings that `wasm-bindgen` generates during the build, in the version from `Cargo.lock`

The exception covers only the web app, and only while it watches accounts. Any other script needs a change to this section and to the checks below, approved by the owner.

- The [native source guard](../scripts/check-native-source.sh) rejects tracked JavaScript, TypeScript and package metadata, and every web page except `index.html`. It looks at file names only.
- The [Android policy](../scripts/sast-android.py) rejects `android.webkit` in the app's sources.
- The [site check](../scripts/check-site-scripts.py) reads the built site. It accepts only the known files, one inline script with the known hash and a page policy that allows nothing more. It rejects event handlers, script links, frames and scripts in the icon. In `voyager.js` it searches for ways to run other code, such as `eval`, imports, workers and outside addresses. The search is a guard against accidents. It can't prove what the bindings do, so review updates of `wasm-bindgen` and new browser functions in the web crate.

## Static and dynamic security checks

These jobs in [Offline tests](../.github/workflows/test.yml) use the same checked-out revision. They implement selected [OWASP CI/CD controls](https://cheatsheetseries.owasp.org/cheatsheets/CI_CD_Security_Cheat_Sheet.html). They do not test third-party services or establish OWASP certification.

| Job | Scope | Failure conditions |
| --- | --- | --- |
| SAST - Rust and Android | [Rust production targets](../scripts/sast-rust.sh), [Clippy API policy](../scripts/sast/clippy.toml), [Android release lint and manifest rules](../scripts/sast-android.py) | Disallowed calls such as process creation and environment enumeration, selected panic and unsafe-code lints, Android errors or Security warnings, an unexpected permission or app component, a web view, or a missing backup exclusion. A compile-only negative fixture checks policy loading. |
| Web app | [Browser code lints](../scripts/sast-web.sh), page and storage tests, [site build](../scripts/web-build.sh) compared twice, [scripts in the built site](../scripts/check-site-scripts.py), [smoke test in Chrome](../scripts/web-smoke.py) | The same production API policy as other Rust code, a loader that does not match its policy hash, a provider missing from the page's policy, two builds that differ, or a script in the built site that the [JavaScript policy](#javascript) doesn't allow. In Chrome, the wrong one of two accounts with the same name, a request before the confirmation or to another host, or an error in the console. |
| Android app | [Screen tests](../android/app/src/test/java/com/ravenridge/voyager/) on the JVM with the host build of the JNI library | The wrong one of two accounts with the same name when receiving or opening a balance file, or a wrong number of accounts that hold a coin. |
| DAST - Offline binaries and JNI | [Linux process tests](../scripts/dast.py) and [host JVM fixture](../scripts/dast/NativeWallet.java) | Unexpected exit status, output, network system calls or extra program executions on the tested CLI and desktop paths. JNI failures include an unavailable OS randomness source, accepting demo data as an import, breaking a valid import, and an export of the app that the fixture never calls or declares with other types. |

The production Rust policy excludes test targets so loopback fixtures can run. The existing workspace job still runs Clippy on all targets. Android Lint may report additional non-security warnings, including incompatible AndroidX lifecycle lint extensions. Inspect those warnings separately. The packaged APK permission check also runs in the Android build job.

The dynamic suite uses synthetic inputs in a temporary directory and clears inherited application settings. Linux strace follows the CLI and desktop processes and denies socket creation during these tests. A failed socket attempt also fails the job. This is a regression check for the exercised paths, not a network sandbox for arbitrary code. The JVM loads the Linux build of the JNI library. It does not run Compose, emulate Android, measure entropy, or exercise live providers. The application has no dashboard HTTP listener to scan.

### Run locally

Use the Linux dependencies from the README, the [Android build environment](android.md#rebuild-from-a-commit), JDK 21, Python 3.11+ and strace. Linux must allow tracing child processes. Run from the repository root with the default Cargo target directory. No user account, RPC service, private key or signing identity is required.

```bash
cargo fetch --locked --target x86_64-unknown-linux-gnu
scripts/sast-rust.sh
"$GRADLE" -p android --no-daemon --no-build-cache --dependency-verification strict \
  --console plain :app:lintRelease -x :app:buildRust
python3 scripts/sast-android.py
cargo build --frozen --workspace
python3 scripts/dast.py
```

The lint step skips JNI packaging. The separate Android rebuild job compiles both device ABIs. The release lint report is generated at `android/app/build/reports/lint-results-release.xml`. Keep reports and traces local because they can contain file paths.
