# Contributing

## Before you start

- For a small fix, open a pull request.
- For anything larger, open an issue first, so that nobody does the work twice.

[docs/architecture.md](docs/architecture.md) explains how the code is organised.

## Check your change

```sh
cargo install cargo-deny --locked   # once
./check
```

`./check` runs the formatter, the linter, all tests and the dependency rules. It opens browser windows for about a minute. Use `./check --quick` to skip the release build.

## Rules

- **Fix a bug with a test.** The test must fail before the fix and pass after it.
- **No Chromium,** and no parts of it. `./check` refuses the known crates.
- **`unsafe` code** goes only in `crates/queen-engine-webkit` and `crates/queen-mac-model`, with a comment that says why it is safe.
- **Text from a web page is untrusted.** It must never be able to look like a message from the browser.
- **Claims need evidence.** A speed or privacy claim needs the script and the raw data in the same pull request.
- **No bot tricks.** We do not accept code that solves CAPTCHAs or hides automation from websites.

By contributing, you agree that your work is under the [MPL-2.0](LICENSE).
