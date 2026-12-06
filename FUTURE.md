# Future Work

## Project

- Add a `cargo semver-checks` CI job after 1.0.

## URLs

- Add an opt-in parse for a URL with user info, which returns the user info as its own value.
    - A `WebUrl` never holds user info & `FromStr` keeps rejecting it, so this is additive.

## Serialization

- Add an optional `serde` feature like the `address` crate has.
