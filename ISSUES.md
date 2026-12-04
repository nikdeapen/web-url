# Issues

## Project

- Decide the `address` plan before 1.0, since its types are in the public API.
    - `address` is at 0.24 with open breaking changes, like the `IPAddress` rename.

## Parse

- Reject a host whose final label is a hex number, like `0x7f000001`.
    - It parses as a domain here but as `127.0.0.1` under the WHATWG rules.
    - The check belongs in the `address` domain validation.

## Errors

- Decide if `InvalidUrlError` redacts the URL in its `Debug` output.
    - A rejected `http://user:pass@host/` prints the credentials.
