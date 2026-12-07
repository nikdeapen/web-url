# web-url

[![Build](https://github.com/nikdeapen/web-url/actions/workflows/build.yml/badge.svg)](https://github.com/nikdeapen/web-url/actions/workflows/build.yml)
[![Crates.io](https://img.shields.io/crates/v/web-url.svg)](https://crates.io/crates/web-url)
[![Docs.rs](https://docs.rs/web-url/badge.svg)](https://docs.rs/web-url)
[![License](https://img.shields.io/crates/l/web-url.svg)](https://github.com/nikdeapen/web-url/blob/master/LICENSE)

This library aids in processing web-based URLs — URLs in the format
`scheme://host:port/path?query#fragment` — with strict validation, normalizing parsers, & borrowed
component types.

## Usage

```toml
web-url = "0.13.0"
```

## Example

```rust
use std::str::FromStr;
use web_url::{QueryParam, WebUrl};

// Parsing normalizes the URL: the scheme & host are lowercased & the port is rewritten.
let url: WebUrl = WebUrl::from_str("HTTPS://Example.com:0443/path?key=value#section").unwrap();
assert_eq!(url.as_str(), "https://example.com:443/path?key=value#section");
assert_eq!(url.scheme().as_str(), "https");
assert_eq!(url.host().to_string(), "example.com");
assert_eq!(url.port(), Some(443));
assert_eq!(url.path().as_str(), "/path");
assert_eq!(url.query().unwrap().as_str(), "?key=value");
assert_eq!(url.fragment().unwrap().as_str(), "#section");

// URLs can be mutated in place; a URL parsed without a path gets the path '/'.
let param: QueryParam = QueryParam::try_from("page=2").unwrap();
let url: WebUrl = WebUrl::from_str("https://example.com").unwrap().with_param(param);
assert_eq!(url.as_str(), "https://example.com/?page=2");
```

## Features

The dependencies are the [`address`](https://crates.io/crates/address) &
[`enc`](https://crates.io/crates/enc) crates. The following optional feature adds a dependency:

- `serde`: Adds the `Serialize` & `Deserialize` impls of `WebUrl` & the component types. Each is
  written as its string in every format. It turns on the `serde` feature of `address` too.
    - A `WebUrl` is normalized when it is read.
    - A component type borrows from the input, so it is only read from a string without escapes, or
      from a borrowed byte string that is UTF-8.

The crate is `no_std` & always needs `alloc`, since a `WebUrl` owns its string. The following
feature selects what it builds on:

- `std`: Turns on the `std` features of `address` & `serde`. For the re-exported `address` crate,
  this adds the `std::net::ToSocketAddrs` impls of its endpoint, authority & socket types. (default)

Without `std` the crate builds for targets that have `alloc` but not `std`:

```toml
web-url = { version = "0.13.0", default-features = false }
```

## Rust Version

The minimum supported Rust version is the `rust-version` in `Cargo.toml`, which the build checks.
Raising it is a breaking change.

## The URL Format

```text
scheme://host:port/path?query#fragment
```

The format is a subset of the [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-3) URI
syntax: the authority is required, user info is rejected, & the path is never empty. The port,
query, & fragment are optional.

The accepted chars follow RFC 3986: the path accepts the `pchar` chars plus '/', & the query &
fragment also accept '?'. A '%' char begins a percent-encoded octet & must be followed by two hex
digits, so `%zz` is rejected.

A host with a trailing dot is rejected, so `http://example.com./` is an `Error::InvalidHost`
error. The dot is not removed, since `example.com.` & `example.com` are different origins to a
browser.

A URL never holds user info, like the `user:pass@` of `https://user:pass@example.com/`:

- A URL with user info is an `Error::UserInfoNotSupported` error, in every form of it.
- The user info is rejected rather than dropped, so credentials are never lost silently.
- A parsed URL can be logged, compared, or used as a key without carrying a password.
- [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110#section-4.2.4) advises a recipient to treat
  user info in an `http` URL as an error, since it can disguise the host
  (`http://trusted.com@evil.com/`).

This is a guarantee of the `WebUrl` type & parsing will keep rejecting user info.

Code that needs the user info, like a database or proxy client, can split it off with
`WebUrl::parse_with_user_info`. The user info is returned as a `UserInfo` beside the URL:

```rust
use web_url::{UserInfo, WebUrl};

let (url, user_info) = WebUrl::parse_with_user_info(b"https://user:p%40ss@example.com/").unwrap();
let user_info: UserInfo = user_info.unwrap();
assert_eq!(url.as_str(), "https://example.com/");
assert_eq!(user_info.username(), "user");
assert_eq!(user_info.decoded_password().unwrap().as_deref(), Some("p@ss"));
assert_eq!(user_info.to_url_string(&url), "https://user:p%40ss@example.com/");
```

- The user info follows RFC 3986, so an '@' char in it is written as `%40` & a ':' char in the
  username as `%3A`, since the username ends at the first ':'.
- The `Debug` output of a `UserInfo` never shows its username or password & it has no `Display`
  output, since some services put a token in the username.
- A `UserInfo` can also be made from its percent-encoded text with `UserInfo::new` or
  `UserInfo::from_parts`, to write it into a URL with `to_url_string`.
- `WebUrl::to_string_with_decoded_user_info` writes a URL with a plain username & password, which
  are percent-encoded like a decoded param, so a ':' or '@' char in them is safe.

## Normalization

Parsed URLs are always normalized: the scheme & host are lowercased, an IP address host is rewritten
in the canonical `address` form (`[0:0:0:0:0:0:0:1]` -> `[::1]`), an empty port is dropped along
with its ':', a port with leading zeros is rewritten, & a URL parsed without a path gets the path
'/'.

The normalization never depends on the scheme. A default port is kept as written, so
`http://host:80/` & `http://host/` are different URLs.

The path is normalized by the [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-6.2.2)
rules:

- The percent-encoded octet of an unreserved char is decoded (`%7Euser` -> `~user`). The unreserved
  chars are the letters, the digits, & `-._~`.
- Any other percent-encoded octet has its hex digits uppercased (`%2f` -> `%2F`). A reserved char is
  never decoded, so `%2F` & '/' stay distinct.
- The dot-segments are removed (`/a/../b` -> `/b`). A dot-segment may spell its dots as `%2e`, so
  `/a/%2e%2e/b` is also `/b`.

In the query & fragment a percent-encoded octet only has its hex digits uppercased (`?q=%c3%a9` ->
`?q=%C3%A9`). No octet is decoded there, so `?%7E` & `?~` stay distinct.

Parsing with `TryFrom<String>` reuses the allocation when the URL is already normalized & recovers
the original string on error. Parsing bytes with `WebUrl::parse` skips the UTF-8 check, since a URL
is ASCII.

## Default Ports

The default port of a scheme is opt-in, since a URL keeps its port as written:

- `Scheme::default_port` gets the default port of a known scheme: `http`, `https`, `ws`, `wss`, &
  `ftp`. More schemes may become known in a later version.
- `WebUrl::port_or_default` gets the port, or the default port of the scheme if the URL has no port.
- `WebUrl::remove_default_port` removes the port if it is the default port of the scheme. The port
  is not kept removed, so a later mutation can set it again.

URLs are still equal by their strings, so two URLs that differ by a default port are equal once it
is removed from both:

```rust
use std::str::FromStr;
use web_url::WebUrl;

let explicit: WebUrl = WebUrl::from_str("https://example.com:443/").unwrap();
let implicit: WebUrl = WebUrl::from_str("https://example.com/").unwrap();
assert_ne!(explicit, implicit);

assert_eq!(explicit.port(), Some(443));
assert_eq!(implicit.port(), None);
assert_eq!(implicit.port_or_default(), Some(443));

let explicit: WebUrl = explicit.without_default_port();
assert_eq!(explicit.as_str(), "https://example.com/");
assert_eq!(explicit, implicit);
```

## Component Types

The component types are borrowed, validated views. The `WebUrl` accessors return them borrowing from
the URL string & they can also be created from their own strings.

- `Scheme`: A lowercase URL scheme, with `HTTP` & `HTTPS` constants & the default port of a known
  scheme.
- `Path`: A URL path starting with '/', with an iterator for its segments.
- `Query`: A URL query starting with '?', with an iterator for its `QueryParam`s.
- `QueryParam`: A query parameter with a name & an optional value.
- `Fragment`: A URL fragment starting with '#'.

The host is an `address::HostRef`, either a domain name or an IP address. The `address` crate is
re-exported as `web_url::address`.

## Encoding & Decoding

The component types hold their text as it appears in the URL, which is still percent-encoded. The
`decoded` accessors get the plain text, which is borrowed when there is nothing to decode:

- `Path::decoded_segments` iterates the decoded segments. An encoded '/' char (`%2F`) stays in its
  segment.
- `QueryParam::decoded_name` & `QueryParam::decoded_value` decode the name & the value. A '+' char
  is a space in these, as in the `application/x-www-form-urlencoded` format.
- `Query::decoded_param` gets the first parameter with a decoded name.
- `Fragment::decoded_value` decodes the fragment. A '+' char is not a space here.

Decoded text that is not valid UTF-8 is an `Error::InvalidUtf8` error.

The `decoded` mutations take plain text & percent-encode it as it is written to the URL:

- `add_decoded_segment` adds a decoded segment to the end of the path. A '/' char in the segment is
  written as `%2F`, so it stays in the segment.
    - A path that ends with a '/' has an empty last segment, which the added segment replaces
      (`/a/` + `b` -> `/a/b`).
    - A `.` or `..` segment is an `Error::InvalidPathSegment` error. A dot-segment cannot be
      escaped, since `%2e` is equivalent to a '.' char.
- `add_decoded_param`, `remove_decoded_params`, & `replace_decoded_params` are the query parameter
  mutations for a decoded name & value. A parameter is matched by its decoded name, so `%61=1` is
  matched by the name `a`.
- Every char is encoded but the RFC 3986 unreserved chars: the letters, the digits, & `-._~`. A
  space is written as `%20` & never as a '+' char.

```rust
use std::borrow::Cow;
use std::str::FromStr;
use web_url::{QueryParam, WebUrl};

let text: &str = "https://example.com/my%20files/a%2Fb?q=rust+%26+cargo";
let url: WebUrl = WebUrl::from_str(text).unwrap();

let segments: Vec<Cow<str>> = url.path().decoded_segments().collect::<Result<_, _>>().unwrap();
assert_eq!(segments, ["my files", "a/b"]);

let param: QueryParam = url.query().unwrap().decoded_param("q").unwrap();
assert_eq!(param.value(), Some("rust+%26+cargo"));
assert_eq!(param.decoded_value().unwrap().as_deref(), Some("rust & cargo"));

let url: WebUrl = url.with_decoded_param("tag", Some("c++ & rust"));
assert_eq!(url.query().unwrap().as_str(), "?q=rust+%26+cargo&tag=c%2B%2B%20%26%20rust");

let url: WebUrl = url.with_decoded_segment("notes v2.txt").unwrap();
assert_eq!(url.path().as_str(), "/my%20files/a%2Fb/notes%20v2.txt");
```

## Mutations

URLs can be mutated in place & every mutation keeps the URL normalized:

- `set_scheme`, `set_host`, `set_port`, `set_path`, `set_query`, & `set_fragment` set their
  component. The port, query, & fragment are removed by setting them to `None`.
- `remove_default_port` removes the port if it is the default port of the scheme.
- `add_param` appends a query parameter, `remove_params` removes every parameter with a name, &
  `replace_params` replaces every parameter with a name with a single parameter.
- A parameter name is matched as it appears in the URL, without decoding it. The hex digits of a
  percent-encoded octet match in either letter case, so the name `%2f` matches `%2F`.
- `QueryParam::is_name` & `QueryParam::is_decoded_name` match a name the same ways, so every
  parameter with a name can be found in `Query::params`.
- `add_segment` adds a percent-encoded segment to the end of the path. It is normalized like a
  segment of a parsed path. A dot-segment or a char that is not valid in a segment, like a '/' or
  '?', is an `Error::InvalidPathSegment` error.

The `with_scheme`, `with_host`, `with_port`, `without_default_port`, `with_path`, `with_query`,
`with_fragment`, `with_param`, `without_params`, & `with_replaced_params` variants chain on owned
URLs. The decoded mutations chain with `with_decoded_segment`, `with_decoded_param`,
`without_decoded_params`, & `with_replaced_decoded_params`.

The `with_segment` & `with_decoded_segment` variants can fail, so they return a `ValueError` that
holds the unchanged URL.

## Reference Resolution

`WebUrl::join` resolves a reference against a base URL by the
[RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-5.2) rules. The reference is a URL or a
relative reference, which keeps the start of the base URL:

- A reference with a scheme is a URL on its own (`https://other.com/x`).
- A reference that starts with `//` keeps the scheme (`//other.com/x`).
- A reference that starts with a '/' also keeps the host & port (`/x`).
- A reference that starts with a '?' also keeps the path (`?x=1`).
- A reference that starts with a '#' or is empty also keeps the query (`#x`).
- Any other reference is a relative path, which replaces the last segment of the path (`x`, `./x`,
  `../x`).

The fragment of the base URL is never kept & the resolved URL is normalized. The resolution is
strict: a reference with a scheme must be a whole URL, so `https:x` is an error rather than a
relative path, & no char of the reference is trimmed or rewritten.

```rust
use std::str::FromStr;
use web_url::WebUrl;

let base: WebUrl = WebUrl::from_str("https://example.com/docs/guide/intro?v=1#top").unwrap();
let join = |reference: &str| base.join(reference).unwrap().to_string();

assert_eq!(join("setup"), "https://example.com/docs/guide/setup");
assert_eq!(join("../api/"), "https://example.com/docs/api/");
assert_eq!(join("/about"), "https://example.com/about");
assert_eq!(join("?v=2"), "https://example.com/docs/guide/intro?v=2");
assert_eq!(join("#end"), "https://example.com/docs/guide/intro?v=1#end");
assert_eq!(join("//cdn.example.com/app.js"), "https://cdn.example.com/app.js");
assert_eq!(join("http://other.com"), "http://other.com/");
```

## Issues & Contributing

See [ISSUES.md](https://github.com/nikdeapen/web-url/blob/master/ISSUES.md) for issues,
[FUTURE.md](https://github.com/nikdeapen/web-url/blob/master/FUTURE.md) for future work &
[CONTRIBUTING.md](https://github.com/nikdeapen/web-url/blob/master/CONTRIBUTING.md) for guidelines.
