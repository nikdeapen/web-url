# Future Work

## Project

- Decide the `no_std` + `alloc` feature layout before 1.0.
    - Gating existing items behind a new feature after 1.0 is a breaking change.
- Add a CI job that tests with the latest & the minimal dependency versions.
- Add a `cargo semver-checks` CI job after 1.0.

## URLs

- Add an opt-in parse for a URL with user info, which returns the user info as its own value.
    - A `WebUrl` never holds user info & `FromStr` keeps rejecting it, so this is additive.

## Normalization

- Decide each of these before 1.0, since they change which URLs are equal.
- Elide ports for known protocols like http.
- Normalize trailing dots in domain parsing: `example.com.`.

## Serialization

- Add a `parse(&[u8])` entry point like the `address` types; URLs are ASCII, so no UTF-8 pass.
- Add an optional `serde` feature like the `address` crate has.

## Testing

- Add fuzz or property tests for the parse & normalize invariants.
- Property-test `canonical_path_len` against `write_canonical_path`; they are different algorithms.
