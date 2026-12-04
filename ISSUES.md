# Issues

## Project

- Decide the `address` plan before 1.0, since its types are in the public API.
    - `address` is at 0.24 with open breaking changes, like the `IPAddress` rename.
- Add `# Errors` sections to the fallible public fns.
- Fix the `# URLs` heading level in `NOTES.md`.

## Parse

- Reject a host whose final label is a hex number, like `0x7f000001`.
    - It parses as a domain here but as `127.0.0.1` under the WHATWG rules.
    - The check belongs in the `address` domain validation.
- Decide if a `%2e` dot-segment is removed or rejected.
    - `/a/%2e%2e/b` keeps the segment here but is `/b` under the WHATWG rules.

## Errors

- Decide if `InvalidUrlError` redacts the URL in its `Debug` output.
    - A rejected `http://user:pass@host/` prints the credentials.
- Put `#[non_exhaustive]` before the derives on `ParseError`.

## Parts

- Write the `QueryParam` `Display` & `Debug` output without allocating a `String`.
    - The `Debug` output also skips the escaping the other parts get from `str`.

## Style

- Order the `pub use` groups before the `pub(crate) use` groups in the `mod.rs` files.
- Split `WebUrl::rebuild_query` into helpers.
