# Notes

## Project

- The crate is `no_std`, since nothing in it needs `std`.
- The crate always needs `alloc`, since a `WebUrl` owns its string.
- The `std` & `serde` features turn on the same features of `address`, since it is re-exported.
- `address` 0.29 is set for 1.0, but stays at 0.29 until it has been used for a long time.
- The crate goes to 1.0 in sync with `address`, since `address` types are in its public API.
- Without `std`, resolving a host through `web_url::address` needs a direct `address` dependency.

## URLs

- URLs are ASCII-only by design. Other characters must be IDNA or percent encoded.
- URL parts are not string-equal by design. This is to avoid confusion with `#frag` & `frag` etc.
- An empty query is still a query: `/?` has one parameter with an empty name and a `None` value.
- A `%2e` dot-segment is removed like a literal one. RFC 3986 defines `%2e` & '.' as equivalent.
- An octet is only decoded in the path. In the query & fragment only its hex digits are uppercased.
- A text fragment escapes a '-' char as `%2D`, so decoding an octet there would change the fragment.
- A URL that is signed over its exact query string must be signed with uppercase hex digits.
- A query parameter name matches in either letter case of the hex digits of its octets.
- A reserved char is never decoded by the normalization, so `%2F` & '/' stay distinct in a path.
- A '+' char is a space in a decoded query parameter, but not in a decoded path segment.
- A space in decoded text is written as `%20`, which is a space in a path & in a query parameter.
- A decoded `.` or `..` path segment cannot be written, since `%2e` is equivalent to a '.' char.
- A segment added to a path that ends with a '/' replaces its empty last segment.
- The user info runs to the last '@' char of the authority, so an '@' char in it must be `%40`.
- A reference is resolved strictly: `http:x` is a URL with no authority, not a relative path.
- A relative path with a ':' char in its first segment must start with `./`, like `./a:b`.
- A resolved reference never keeps the fragment of the base URL.
- A default port is never removed by the parse, so `http://host:80/` & `http://host/` differ.
- The normalization never depends on the scheme, so a newly known scheme cannot change equality.
- Setting the scheme keeps the port as written, even when it is the default port of the scheme.
- A host with a trailing dot is rejected, so `example.com.` is not a valid host.
- The dot is not removed, since `example.com.` & `example.com` are different origins to a browser.
- Accepting a trailing dot is up to the `address` crate, since the host is its domain type.

## API

- A segment is added as text that is checked, since there is no segment type to validate it before.
- The component types are made from a `&str`, since they are views of a URL string.
- Only `WebUrl::parse` takes bytes, since a URL is often read from the bytes of a request.

## Security

- A `WebUrl` never holds user info, so it cannot carry credentials into a log or an error message.
- User info is rejected rather than dropped, since dropping it would hide that it is gone.
- Parsing will keep rejecting user info, since code can rely on the rejection as a safety check.
- `ValueError<String>` removes the user info from the URL in its `Debug` output.
- The rest of the URL is still printed, so a secret in the path or query can leak.
- `WebUrl::parse_with_user_info` splits the user info off, so the URL that is left never holds it.
- A `UserInfo` has no `Display` impl & its `Debug` output never shows its username or password.
- The username is hidden too, since some services put a token there.
- A serde error never shows the text it read, since a URL or a part of one can hold a secret.
- Decoded text can have any char, like a '/' or a NUL, so it is not safe to use as a file name.
