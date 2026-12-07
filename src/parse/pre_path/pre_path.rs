use crate::ParseError;
use crate::parse::{
    CanonicalHost, CanonicalPort, check_no_user_info, is_authority_end, parse_host, parse_port,
    parse_scheme_len, port_decimal_len, split_authority,
};
use alloc::string::String;

/// The parsing data for a web-based URL before the path.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) struct PrePath {
    /// The length of the scheme.
    pub(crate) scheme_len: usize,

    /// The length of the host in the parsed URL. (including the '[]' brackets)
    pub(crate) host_len: usize,

    /// The IP address & its canonical host string when the host is an IP address.
    pub(crate) ip: Option<CanonicalHost>,

    /// The port. (`None` when the port is absent or empty)
    pub(crate) port: Option<u16>,

    /// The length of the port in the parsed URL. (including the ':')
    pub(crate) port_len: usize,
}

impl PrePath {
    //! Construction

    /// Parses the pre-path portion of the URL `s`.
    ///
    /// The scheme & host will be validated but may be uppercase.
    pub(crate) fn parse(s: &str) -> Result<Self, ParseError> {
        let (scheme_len, after_scheme) = parse_scheme_len(s)?;
        let authority: &str = Self::authority(after_scheme);

        // User info is checked first so that every form of it reports the same error.
        // Otherwise its chars fall through & the error depends on where the ':' chars are.
        check_no_user_info(authority)?;

        // The canonical host of an IP address is built once here & carried in the parts.
        // The normalized length, the rewrite check, & the normalized URL all need it.
        let (host_str, port_str) = split_authority(authority);
        let ip: Option<CanonicalHost> = parse_host(host_str)?.map(CanonicalHost::new);
        let port: Option<u16> = parse_port(port_str)?;
        Ok(Self {
            scheme_len,
            host_len: host_str.len(),
            ip,
            port,
            port_len: port_str.len(),
        })
    }

    /// Gets the authority at the start of the text `after_scheme`.
    ///
    /// The authority is split off once, so the user info, host, & port parsers only see its text.
    fn authority(after_scheme: &str) -> &str {
        let authority_len: usize = after_scheme
            .as_bytes()
            .iter()
            .position(|c| is_authority_end(*c))
            .unwrap_or(after_scheme.len());
        after_scheme.split_at(authority_len).0
    }
}

impl PrePath {
    //! Properties

    /// Gets the length of the pre-path string as it appears in the parsed URL.
    pub(crate) const fn len(self) -> usize {
        self.scheme_len + 3 + self.host_len + self.port_len
    }

    /// Gets the index of the host. (just past the "://" that follows the scheme)
    pub(crate) const fn host_start(self) -> usize {
        self.scheme_len + 3
    }

    /// Gets the index just past the host in the parsed URL. (the ':' of a port)
    pub(crate) const fn host_end(self) -> usize {
        self.host_start() + self.host_len
    }

    /// Gets the host string in the parsed URL `s`.
    pub(crate) const fn host_str(self, s: &str) -> &str {
        s.split_at(self.host_end()).0.split_at(self.host_start()).1
    }

    /// Gets the length of the host string in the normalized URL. (including the '[]' brackets)
    ///
    /// - An IP address is written in its canonical form, which may be shorter or longer.
    /// - A domain name keeps its length, since only its letter case is normalized.
    const fn canonical_host_len(self) -> usize {
        match self.ip {
            Some(ip) => ip.as_str().len(),
            None => self.host_len,
        }
    }

    /// Gets the index just past the host in the normalized URL.
    pub(crate) const fn canonical_host_end(self) -> usize {
        self.host_start() + self.canonical_host_len()
    }

    /// Gets the length of the port string in the normalized URL. (including the ':')
    ///
    /// - This is 0 when there is no port.
    /// - It is shorter than `port_len` when the parsed port was empty or had leading zeros.
    pub(crate) const fn canonical_port_len(self) -> usize {
        match self.port {
            Some(port) => 1 + port_decimal_len(port),
            None => 0,
        }
    }

    /// Gets the length of the pre-path string in the normalized URL.
    pub(crate) const fn canonical_len(self) -> usize {
        self.canonical_host_end() + self.canonical_port_len()
    }

    /// Checks if the host must be rewritten to normalize the parsed URL `s`.
    ///
    /// - This is set when the host is an IP address that is not written in its canonical form.
    /// - The letter case is excluded since it is normalized in place & never changes the length.
    pub(crate) fn needs_host_rewrite(self, s: &str) -> bool {
        match self.ip {
            Some(ip) => !ip.as_str().eq_ignore_ascii_case(self.host_str(s)),
            None => false,
        }
    }
}

impl PrePath {
    //! Operations

    /// Makes the scheme & host prefix of the normalized `url` lowercase.
    ///
    /// The port is excluded since it is all digits & unaffected by the letter case.
    pub(crate) fn make_lowercase(self, url: &mut str) {
        url[..self.canonical_host_end()].make_ascii_lowercase()
    }

    /// Writes the normalized pre-path of the parsed URL `s` to `url`, apart from its letter case.
    ///
    /// An IP address host is written in its canonical form & the port without leading zeros.
    pub(crate) fn write_normalized(self, s: &str, url: &mut String) {
        url.push_str(&s[..self.host_start()]);
        match self.ip {
            Some(ip) => url.push_str(ip.as_str()),
            None => url.push_str(self.host_str(s)),
        }
        if let Some(port) = self.port {
            url.push_str(CanonicalPort::new(port).as_str());
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ParseError;
    use crate::ParseError::{InvalidHost, InvalidScheme, UserInfoNotSupported};
    use crate::parse::{CanonicalHost, PrePath};
    use address::{IPv4Address, IPv6Address};

    #[test]
    fn pre_path() {
        let test_cases: &[(&str, Result<PrePath, ParseError>)] = &[
            ("scheme:/", Err(InvalidScheme)),
            ("!://", Err(InvalidScheme)),
            ("scheme://", Err(InvalidHost)),
            (
                "scheme://host",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: None,
                    port_len: 0,
                }),
            ),
            (
                "scheme://127.0.0.1",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 9,
                    ip: Some(CanonicalHost::new(IPv4Address::LOCALHOST.to_ip())),
                    port: None,
                    port_len: 0,
                }),
            ),
            ("scheme://::1", Err(InvalidHost)),
            (
                "scheme://[::1]",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 5,
                    ip: Some(CanonicalHost::new(IPv6Address::LOCALHOST.to_ip())),
                    port: None,
                    port_len: 0,
                }),
            ),
            (
                "scheme://[::1]:80",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 5,
                    ip: Some(CanonicalHost::new(IPv6Address::LOCALHOST.to_ip())),
                    port: Some(80),
                    port_len: 3,
                }),
            ),
            (
                "scheme://[::1]:80/the/path",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 5,
                    ip: Some(CanonicalHost::new(IPv6Address::LOCALHOST.to_ip())),
                    port: Some(80),
                    port_len: 3,
                }),
            ),
            (
                "scheme://host?query",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: None,
                    port_len: 0,
                }),
            ),
            (
                "scheme://host#frag",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: None,
                    port_len: 0,
                }),
            ),
            (
                "scheme://host:80?query",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: Some(80),
                    port_len: 3,
                }),
            ),
            // An empty port has no value, but its ':' is still part of the parsed URL.
            (
                "scheme://host:/p",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: None,
                    port_len: 1,
                }),
            ),
            ("scheme://?query", Err(InvalidHost)),
            ("scheme://#frag", Err(InvalidHost)),
            // Every form of user info reports the same error.
            ("scheme://user@host", Err(UserInfoNotSupported)),
            ("scheme://user:pass@host", Err(UserInfoNotSupported)),
            ("scheme://user:pass@host:80/p", Err(UserInfoNotSupported)),
            ("scheme://@host", Err(UserInfoNotSupported)),
            ("scheme://user@[::1]:80", Err(UserInfoNotSupported)),
            // An '@' char outside the authority is not user info.
            (
                "scheme://host/a@b",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: None,
                    port_len: 0,
                }),
            ),
            (
                "scheme://host?a@b",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: None,
                    port_len: 0,
                }),
            ),
            (
                "scheme://host#a@b",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 4,
                    ip: None,
                    port: None,
                    port_len: 0,
                }),
            ),
            // The authority of a bracketed host ends at the '?' or '#' char too.
            (
                "scheme://[::1]?query",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 5,
                    ip: Some(CanonicalHost::new(IPv6Address::LOCALHOST.to_ip())),
                    port: None,
                    port_len: 0,
                }),
            ),
            (
                "scheme://[::1]:80#frag",
                Ok(PrePath {
                    scheme_len: 6,
                    host_len: 5,
                    ip: Some(CanonicalHost::new(IPv6Address::LOCALHOST.to_ip())),
                    port: Some(80),
                    port_len: 3,
                }),
            ),
        ];
        for (input, expected) in test_cases {
            let result: Result<PrePath, ParseError> = PrePath::parse(input);
            assert_eq!(result, *expected, "input={}", input);
        }
    }
}
