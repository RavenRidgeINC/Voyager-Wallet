# Contributing to Voyager Wallet

Use English for all repository content, commits, reviews, pull requests and issues. Run the [native checks](README.md#verification) for Rust changes.

Use Node.js 24 or 26 and run `node --test` from the repository root. The tests use synthetic data and require no additional packages, blockchain connection, or credentials.

1. Choose one change that can be reviewed on its own. Describe the problem and the expected outcome.
2. Work in a branch or fork. Include tests for the normal and failure cases. For interface changes, check the result on mobile and desktop.
3. Open a pull request with verification steps, test results, and any changes to the data that leaves the device. Identify the source and license of any third-party material you include.

## Review checklist

- Check that balances, fees, and simulation results belong to the selected account and network. Test tokens that share a symbol across two networks.
- Use integers in the smallest unit. Test decimal precision limits, spending the exact available balance, being one unit short of the fee, and ambiguous input.
- Keep the browser demo usable offline. Use mock responses in network tests. Make data retrieval failures visible.
- Use synthetic data. Keep recovery phrases, private keys, private addresses, raw logs, and access tokens out of submissions.

Send sensitive findings through [private reporting](SECURITY.md). Use public issues for design questions, interface behavior, and non-sensitive test results.
