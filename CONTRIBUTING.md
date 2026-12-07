# Contributing

This guide outlines how contributions should be made to the codebase.

## Pull Requests

The `master` branch is protected, so every change is made on a branch & merged with a pull request.

- Each pull request is one coherent change.
- The build workflow must pass. Its checks include:

```sh
cargo fmt --all -- --check
cargo test --all-features
cargo clippy --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps
cargo clippy --no-default-features --features serde --target thumbv7em-none-eabihf -- -D warnings
cargo test --no-default-features --features serde --lib
cargo fmt --manifest-path fuzz/Cargo.toml -- --check
cargo clippy --manifest-path fuzz/Cargo.toml -- -D warnings
```

## Commits

A commit message is a tag & one sentence, with no description.

```text
[web_url] Added the path segment mutations.
```

The tag is the area of the change, like `[parse]`, `[web_url]` or `[serde]`. It is `[cargo]` for the
project outside of `src/` & `[*]` for a change across many areas.

## Fuzzing

The `fuzz` directory has the `cargo fuzz` targets. They need nightly Rust.

```sh
cargo +nightly fuzz list
cargo +nightly fuzz run parse -- -dict=fuzz/web-url.dict
```

The dictionary gives the fuzzer the URL tokens that it is unlikely to find by itself.

Each target checks the crate against a second implementation of the documented rules:

- `parse`: the parser & its normalization, one part of the URL at a time, & the user info split.
- `join`: the reference resolution, with the algorithm of RFC 3986.
- `mutate`: the mutation of each part, which must be the same as parsing the URL with that part, &
  the URL string with decoded user info.
- `params`: the query param mutations, with the params as a list.
- `parts`: the component types, their iterators, their decoded text, & the user info.
- `serde`: the serde impls, which read every form of a URL by the rules of `parse`.

The `join`, `mutate`, & `params` targets take a URL on the first line & their other input on the
rest.
