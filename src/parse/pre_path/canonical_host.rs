use address::IPAddress;
use core::fmt::{Debug, Formatter, Write};

/// An IP address & its canonical host string, written to a stack buffer.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq)]
pub(crate) struct CanonicalHost {
    ip: IPAddress,
    buffer: [u8; Self::MAX_LEN],
    len: usize,
}

impl CanonicalHost {
    //! Limits

    /// The maximum length of a canonical host string.
    const MAX_LEN: usize = "[ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255]".len();
}

impl CanonicalHost {
    //! Construction

    /// Creates the canonical host string for the `ip`.
    ///
    /// An IPv6 address is bracketed, as it appears in a URL. The canonical form is the `address`
    /// display, so it is lowercase & its zero groups are elided.
    pub(crate) fn new(ip: IPAddress) -> Self {
        let mut host: Self = Self {
            ip,
            buffer: [0; Self::MAX_LEN],
            len: 0,
        };

        let result: core::fmt::Result = match ip {
            IPAddress::V4(ip) => write!(host, "{}", ip),
            IPAddress::V6(ip) => write!(host, "[{}]", ip),
        };
        // The buffer fits the longest canonical host, so this cannot fail. It is asserted in every
        // build since a partial write would silently put a truncated host in the URL rather than
        // fail.
        assert!(result.is_ok(), "the canonical host of '{}' is too long", ip);

        host
    }
}

impl CanonicalHost {
    //! Properties

    /// Gets the IP address.
    pub(crate) const fn ip(&self) -> IPAddress {
        self.ip
    }

    /// Gets the canonical host string.
    pub(crate) const fn as_str(&self) -> &str {
        let (bytes, _) = self.buffer.split_at(self.len);
        debug_assert!(core::str::from_utf8(bytes).is_ok());

        unsafe { core::str::from_utf8_unchecked(bytes) }
    }
}

impl Debug for CanonicalHost {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Debug::fmt(self.as_str(), f)
    }
}

impl Write for CanonicalHost {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end: usize = self.len + s.len();
        if end > Self::MAX_LEN {
            Err(core::fmt::Error)
        } else {
            self.buffer[self.len..end].copy_from_slice(s.as_bytes());
            self.len = end;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parse::CanonicalHost;
    use address::{IPv4Address, IPv6Address};
    use std::str::FromStr;

    #[test]
    fn new() {
        let test_cases: &[(&str, &str)] = &[
            ("::1", "[::1]"),
            ("0:0:0:0:0:0:0:1", "[::1]"),
            ("2001:DB8::", "[2001:db8::]"),
            ("::FFFF:1.2.3.4", "[::ffff:1.2.3.4]"),
        ];
        for (ip, expected) in test_cases {
            let ip: IPv6Address = IPv6Address::from_str(ip).unwrap();
            let canonical: CanonicalHost = CanonicalHost::new(ip.to_ip());
            assert_eq!(canonical.as_str(), *expected, "ip={}", ip);
            assert_eq!(canonical.ip(), ip.to_ip(), "ip={}", ip);
        }

        let canonical: CanonicalHost = CanonicalHost::new(IPv4Address::LOCALHOST.to_ip());
        assert_eq!(canonical.as_str(), "127.0.0.1");
    }

    #[test]
    fn new_longest() {
        let test_cases: &[(&str, &str)] = &[
            // All eight groups is the longest the display produces; the embedded IPv4 is not used
            // at full width.
            (
                "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255",
                "[ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff]",
            ),
            // The embedded-IPv4 form only appears when the leading groups are zero, so it is
            // shorter.
            ("::ffff:255.255.255.255", "[::ffff:255.255.255.255]"),
        ];
        for (ip, expected) in test_cases {
            let ip: IPv6Address = IPv6Address::from_str(ip).unwrap();
            let canonical: CanonicalHost = CanonicalHost::new(ip.to_ip());
            assert_eq!(canonical.as_str(), *expected, "ip={}", ip);
            assert!(
                canonical.as_str().len() <= CanonicalHost::MAX_LEN,
                "ip={}",
                ip
            );
        }
    }
}
