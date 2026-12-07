# Changelog

## Unreleased

### Breaking Changes: API

- Raised the `address` dependency from 0.28 to 0.29. Its types are part of the public API.
- Renamed `ParseError` to `Error` & `InvalidUrlError` to `ValueError<String>`, to match `address`:
    - `ValueError` is generic over the value it keeps, like the `ValueError` of `address`.
    - `InvalidUrlError::url` & `into_url` are now `ValueError::value` & `into_value`.
    - The `Debug` output is `ValueError { value: .., error: .. }` & still has no user info.
- Changed `WebUrl::with_decoded_segment` to return a `ValueError<WebUrl>`, so the URL is not
  dropped on an error.

### Added

- Added `WebUrl::parse_with_user_info` to split the user info off a URL as a `UserInfo`, with its
  username & password. The `WebUrl` still never holds it. Invalid user info is the new
  `Error::InvalidUserInfo` error.
- Added `UserInfo`, the user info of a URL:
    - It has the username & password, both as written & decoded.
    - It can be made from its text with `new` & `from_parts` & written into a URL with
      `to_url_string`.
    - Its `Debug` output never shows the username or password & it has no `Display` output.
- Added `WebUrl::parse` to parse a URL from bytes. A URL is ASCII, so the bytes are checked as ASCII
  rather than as UTF-8.
- Added the `serde` feature, which adds the `Serialize` & `Deserialize` impls of `WebUrl`, `Scheme`,
  `Path`, `Query`, `QueryParam`, & `Fragment`. It also turns on the `serde` feature of `address`.
    - Each is written as its string in every format.
    - The component types borrow from the input, so they are read from a string without escapes.
- Added `WebUrl::add_segment` & `with_segment` to add a percent-encoded segment to the path.
- Added `WebUrl::to_string_with_decoded_user_info` to write a URL with user info from a plain
  username & password, which are percent-encoded like a decoded param.
- Added `Fragment::decoded_value` to get the decoded fragment.
- Made `QueryParam::is_name` & `is_decoded_name` public, so every param with a name can be found.
- Added `no_std` support. The crate always needs `alloc`, since a `WebUrl` owns its string.
- Added the `std` feature, which is on by default. It turns on the `std` feature of `address`, so
  the re-exported types keep their `std::net::ToSocketAddrs` impls.

### Other Changes

- Raised the `enc` dependency from 0.21 to 0.22. It is not part of the public API.
- Fixed the error of a bad port, so `http://host:80:80/` & `http://[::1]:80]/` are `InvalidPort`
  errors rather than `InvalidHost`.
- Fixed the `Debug` output of a `ValueError<String>`, which showed the user info of a URL with a tab
  or a newline among the slashes after its scheme, like `http:/\t/user:pass@host/`.
- Made `WebUrl::host` `const`.
- Changed the Rust version policy, so raising the minimum Rust version is a breaking change.
- Added examples to the docs of `WebUrl`, the component types, & the error types.
- Changed the `Debug` output of `PathSegments`, `DecodedPathSegments`, & `QueryParams` to show the
  separator as a char.

## 0.13.0

### Breaking Changes: Parsing

- Underscores are accepted in a host, so `http://my_service/` & `http://_sip._tcp.example.com/` are
  valid. `DomainRef::is_hostname` checks for a name without underscores.
- A host whose last label is a hex number is rejected, so `http://0x7f000001/` &
  `http://127.0.0.0x1/` are `InvalidHost` errors. A bare `0x` label is rejected too.

### Breaking Changes: API

- Raised the `address` dependency from 0.24 to 0.28. Its types are part of the public API.

### Added

- Added `Scheme::default_port` to get the default port of a known scheme: `http`, `https`, `ws`,
  `wss`, & `ftp`.
- Added `WebUrl::port_or_default` to get the port, or the default port of the scheme if the URL has
  no port.
- Added `WebUrl::remove_default_port` & `WebUrl::without_default_port` to remove the port if it is
  the default port of the scheme.

### Other Changes

- Documented that a default port is never removed by the parse, so `http://host:80/` &
  `http://host/` are different URLs.
- Documented that a host with a trailing dot is rejected, so `http://example.com./` is an
  `InvalidHost` error.

## 0.12.1

### Added

- Added `WebUrl::add_decoded_segment` & `WebUrl::with_decoded_segment` to add a path segment from
  plain text, which is percent-encoded as it is written.
- Added `ParseError::InvalidPathSegment` for a decoded `.` or `..` segment, which cannot be escaped.
- Added `WebUrl::join` to resolve a reference against a base URL by the RFC 3986 rules.

### Other Changes

- Documented that a `WebUrl` never holds user info, which parsing will keep rejecting.

## 0.12.0

### Breaking Changes: Parsing

- A host whose last label is all digits is rejected unless it is an IPv4 address, so `http://1.2.3/`
  & `http://example.1/` are `InvalidHost` errors.
- The percent-encoding of the path is normalized by the
  [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2) rules, which changes the URLs
  that are equal:
    - The octet of an unreserved char is decoded (`%7Euser` -> `~user`).
    - Any other octet has its hex digits uppercased (`%2f` -> `%2F`).
    - A dot-segment that spells its dots as `%2e` is removed (`/a/%2e%2e/b` -> `/b`).
- The octets of the query & fragment have their hex digits uppercased (`?q=%c3%a9` -> `?q=%C3%A9`).
  No octet is decoded there.
- A query parameter name matches in either letter case of the hex digits of its octets, so
  `remove_params` & `replace_params` match `%2F` with the name `%2f`.

### Breaking Changes: API

- Renamed `Error` to `ParseError` & its `InvalidParam` variant to `InvalidQueryParam`.
- Removed `Error::message`. The message is the `Display` output.
- Renamed `Param` to `QueryParam` & changed its constructors:
    - `new` & `new_unchecked` take the whole parameter, like `a=1`.
    - `from_parts` & `from_parts_unchecked` take the name & the optional value.
    - `from_str_unchecked` is removed.
- Replaced `Path::iter_segments` with `Path::segments`, which returns `PathSegments`.
- Replaced `Query::iter_params` with `Query::params`, which returns `QueryParams`.
- Removed `PieceIterator` & `WebUrl::new_unchecked` from the public API.
- Removed the `PartialEq` impls between strings & `WebUrl`, `Scheme`, `Path`, `Query`, `Fragment`,
  & the parameter type. Compare with `as_str` instead.
- Removed the `AsRef<str>` & `Borrow<str>` impls of `Scheme`, `Path`, `Query`, & `Fragment`.
- Removed the `Default` impls of `Query` & `Fragment`.
- Changed the `Debug` output of `WebUrl` & the component types to be quoted like a `str`.
- Raised the `address` dependency from 0.20 to 0.24. Its types are part of the public API.
- Set the minimum Rust version to 1.88.

### Added

- Added the percent-decoding accessors `Path::decoded_segments`, `QueryParam::decoded_name`,
  `QueryParam::decoded_value`, & `Query::decoded_param`.
- Added `ParseError::InvalidUtf8` for decoded text that is not valid UTF-8.
- Added the query parameter mutations for plain text, which is percent-encoded as it is written:
  `add_decoded_param`, `remove_decoded_params`, & `replace_decoded_params`, with their
  `with_decoded_param`, `without_decoded_params`, & `with_replaced_decoded_params` variants.
- Added `Query::param` to get the first parameter with a name.
- Added `WebUrl::host_str` to get the host as it appears in the URL.
- Added `Path::value` to get the path without its '/' prefix.
- Added `TryFrom<&str>` for `WebUrl`.
- Added `DoubleEndedIterator` & `FusedIterator` for the path segment & query parameter iterators.

### Other Changes

- Removed the user info from the URL in the `Debug` output of `InvalidUrlError`.
- Made most of the `WebUrl` accessors `const`.
- Checked the URL length before the URL is normalized, so `UrlTooLong` never allocates.
- Reduced the copying in `add_param`, `remove_params`, `replace_params`, & `set_path`.
- Added the `enc` dependency for the percent-encoding.

## 0.11.0 & Earlier

- These releases predate this file. Their changes are in the git history.
