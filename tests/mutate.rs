//! Tests that each mutation gives the same URL as parsing the URL with the new part.

use std::str::FromStr;
use web_url::address::{DomainRef, HostRef, IPv4Address, IPv6Address};
use web_url::{Fragment, Path, Query, QueryParam, Scheme, WebUrl};

/// The parts of a URL, in URL order.
type Parts = [String; 6];

/// The URLs that are mutated, which have each part present & absent.
const URLS: &[&str] = &[
    "http://host/",
    "https://example.com:8080/a/b/?q=1&r#f",
    "s://[::1]/%2F/c?#",
    "ftp://127.0.0.1:21/a%20b",
];

/// The schemes, without the `://` that follows a scheme.
const SCHEMES: &[&str] = &["http", "https", "a+b-c.d2"];

/// The hosts, which change the length of the URL by different amounts.
const HOSTS: &[&str] = &[
    "h",
    "host",
    "a-much-longer-host.example",
    "127.0.0.1",
    "[::1]",
    "[0:0:0:0:0:0:0:1]",
    "[2001:db8::1]",
];

/// The ports.
const PORTS: &[Option<u16>] = &[None, Some(0), Some(80), Some(65535)];

/// The paths, which are normalized like a parsed path.
const PATHS: &[&str] = &[
    "/", "//", "/a", "/a/b/", "/a/../b", "/./", "/%7e/%2f", "/a%2Fb",
];

/// The path segments, which are normalized like a segment of a parsed path.
const SEGMENTS: &[&str] = &["", "b", "%7e", "%2f", "a%2Fb", ".a", "..."];

/// The queries, with the '?' that starts a query.
const QUERIES: &[Option<&str>] = &[None, Some("?"), Some("?a"), Some("?a=1&b"), Some("?%2f")];

/// The fragments, with the '#' that starts a fragment.
const FRAGMENTS: &[Option<&str>] = &[None, Some("#"), Some("#f"), Some("#%2f")];

/// The query params.
const PARAMS: &[&str] = &["", "a", "a=", "a=1", "%2f=%2f"];

/// Gets the URLs that are mutated.
fn urls() -> impl Iterator<Item = WebUrl> {
    URLS.iter().map(|url| WebUrl::from_str(url).unwrap())
}

/// Gets the parts of the `url` from its properties, in URL order.
fn parts_of(url: &WebUrl) -> Parts {
    [
        format!("{}://", url.scheme()),
        String::from(url.host_str()),
        url.port()
            .map_or(String::default(), |port| format!(":{}", port)),
        String::from(url.path().as_str()),
        String::from(url.query().map_or("", |query| query.as_str())),
        String::from(url.fragment().map_or("", |fragment| fragment.as_str())),
    ]
}

/// Parses the `url` with the part at the `index` replaced by the `piece`.
fn with_part(url: &WebUrl, index: usize, piece: &str) -> WebUrl {
    let mut parts: Parts = parts_of(url);
    parts[index] = String::from(piece);
    WebUrl::from_str(parts.concat().as_str()).unwrap()
}

/// Parses the `host`, which is a domain name, an IPv4 address, or a bracketed IPv6 address.
fn host_of(host: &str) -> HostRef<'_> {
    if let Some(ip) = host.strip_prefix('[').and_then(|ip| ip.strip_suffix(']')) {
        HostRef::IPAddress(IPv6Address::from_str(ip).unwrap().to_ip())
    } else if let Ok(ip) = IPv4Address::from_str(host) {
        HostRef::IPAddress(ip.to_ip())
    } else {
        HostRef::Domain(DomainRef::try_from(host).unwrap())
    }
}

#[test]
fn set_scheme() {
    for url in urls() {
        for scheme in SCHEMES {
            let result: WebUrl = url.clone().with_scheme(Scheme::try_from(*scheme).unwrap());
            let expected: WebUrl = with_part(&url, 0, format!("{}://", scheme).as_str());
            assert_eq!(result, expected, "url={} scheme={}", url, scheme);
        }
    }
}

#[test]
fn set_host() {
    for url in urls() {
        for host in HOSTS {
            let result: WebUrl = url.clone().with_host(host_of(host));
            let expected: WebUrl = with_part(&url, 1, host);
            assert_eq!(result, expected, "url={} host={}", url, host);
        }
    }
}

#[test]
fn set_port() {
    for url in urls() {
        for port in PORTS {
            let result: WebUrl = url.clone().with_port(*port);
            let piece: String = port.map_or(String::default(), |port| format!(":{}", port));
            let expected: WebUrl = with_part(&url, 2, piece.as_str());
            assert_eq!(result, expected, "url={} port={:?}", url, port);
        }
    }
}

#[test]
fn set_path() {
    for url in urls() {
        for path in PATHS {
            let result: WebUrl = url.clone().with_path(Path::new(path).unwrap());
            let expected: WebUrl = with_part(&url, 3, path);
            assert_eq!(result, expected, "url={} path={}", url, path);
        }
    }
}

#[test]
fn add_segment() {
    for url in urls() {
        for segment in SEGMENTS {
            let result: WebUrl = url.clone().with_segment(segment).unwrap();
            let path: &str = url.path().as_str();
            let slash: &str = if path.ends_with('/') { "" } else { "/" };
            let expected: WebUrl =
                with_part(&url, 3, format!("{}{}{}", path, slash, segment).as_str());
            assert_eq!(result, expected, "url={} segment={}", url, segment);
        }
    }
}

#[test]
fn set_query() {
    for url in urls() {
        for query in QUERIES {
            let result: WebUrl = url
                .clone()
                .with_query(query.map(|q| Query::new(q).unwrap()));
            let expected: WebUrl = with_part(&url, 4, query.unwrap_or(""));
            assert_eq!(result, expected, "url={} query={:?}", url, query);
        }
    }
}

#[test]
fn set_fragment() {
    for url in urls() {
        for fragment in FRAGMENTS {
            let fragment_value: Option<Fragment> = fragment.map(|f| Fragment::new(f).unwrap());
            let result: WebUrl = url.clone().with_fragment(fragment_value);
            let expected: WebUrl = with_part(&url, 5, fragment.unwrap_or(""));
            assert_eq!(result, expected, "url={} fragment={:?}", url, fragment);
        }
    }
}

#[test]
fn add_param() {
    for url in urls() {
        for param in PARAMS {
            let result: WebUrl = url.clone().with_param(QueryParam::new(param).unwrap());
            let query: String = match url.query() {
                Some(query) => format!("{}&{}", query, param),
                None => format!("?{}", param),
            };
            let expected: WebUrl = with_part(&url, 4, query.as_str());
            assert_eq!(result, expected, "url={} param={}", url, param);
        }
    }
}
