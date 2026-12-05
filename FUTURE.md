# Future Work

## Project

- Decide the `no_std` + `alloc` feature layout before 1.0.
    - Gating existing items behind a new feature after 1.0 is a breaking change.
- Add a `CHANGELOG.md` file.
- Tag the releases in git.
- Add a CI job that tests with the latest & the minimal dependency versions.
- Add a `cargo semver-checks` CI job after 1.0.

## URLs

- Add support for user-info.
    - Decide this before 1.0, since URLs that are rejected today would start to parse.

## Normalization

- Decide each of these before 1.0, since they change which URLs are equal.
- Elide ports for known protocols like http.
- Normalize trailing dots in domain parsing: `example.com.`.
- Decide if the percent-encoding of the query & fragment is normalized like the path.
    - A text fragment escapes a '-' char as `%2D`, so decoding it changes the fragment.
    - A URL that is signed over its exact query string breaks when the query is rewritten.

## Encoding

- Add path segment mutators that percent-encode a decoded segment.
    - A decoded `.` or `..` segment must be refused, since a dot-segment cannot be escaped.

## Mutations

- Add RFC 3986 reference resolution for joining a relative reference onto a base URL.

## Serialization

- Add a `parse(&[u8])` entry point like the `address` types; URLs are ASCII, so no UTF-8 pass.
- Add an optional `serde` feature like the `address` crate has.

## Testing

- Add fuzz or property tests for the parse & normalize invariants.
- Property-test `canonical_path_len` against `write_canonical_path`; they are different algorithms.
