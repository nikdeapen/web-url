use crate::Error;
use crate::Error::InvalidHost;
use address::{DomainRef, IPAddress, IPv4Address, IPv6Address};
use core::str::FromStr;

/// Splits the `authority` into the host string & the port string.
///
/// - The port string is empty or starts with its ':' char.
/// - A host that is not bracketed ends at its first ':' char, since a domain has no ':' char.
/// - So a bad port with a ':' char is still the port, like the `:80:80` of `host:80:80`.
/// - The host will **not** be validated.
pub(crate) fn split_authority(authority: &str) -> (&str, &str) {
    // The chars are found with byte scans, which measured faster than `str::find` here.
    let bytes: &[u8] = authority.as_bytes();
    let host_len: usize = match bracketed_host_len(bytes) {
        Some(host_len) => host_len,
        None => bytes.iter().position(|c| *c == b':').unwrap_or(bytes.len()),
    };
    authority.split_at(host_len)
}

/// Gets the length of the bracketed host that starts the `authority`.
///
/// - A bracketed host is an IPv6 literal, whose own ':' chars are not the port separator.
/// - It ends at its ']' char, when the port or the end of the authority follows that char.
fn bracketed_host_len(authority: &[u8]) -> Option<usize> {
    let close: usize = authority
        .strip_prefix(b"[")?
        .iter()
        .position(|c| *c == b']')?;
    let host_len: usize = "[".len() + close + "]".len();
    match authority.get(host_len) {
        None | Some(b':') => Some(host_len),
        Some(_) => None,
    }
}

/// Parses the optional IP address from the `host` string.
///
/// A host that is not an IP address is validated as a domain, ignoring the letter case.
pub(crate) fn parse_host(host: &str) -> Result<Option<IPAddress>, Error> {
    if let Some(ip) = host.strip_prefix('[') {
        let ip: &str = ip.strip_suffix(']').ok_or(InvalidHost)?;
        let ip: IPv6Address = IPv6Address::from_str(ip).map_err(|_| InvalidHost)?;
        Ok(Some(ip.to_ip()))
    } else if let Ok(ip) = IPv4Address::from_str(host) {
        Ok(Some(ip.to_ip()))
    } else if DomainRef::is_valid_name_ignore_case(host) {
        Ok(None)
    } else {
        Err(InvalidHost)
    }
}

#[cfg(test)]
mod tests {
    use crate::Error;
    use crate::Error::InvalidHost;
    use crate::parse::{parse_host, split_authority};
    use address::{IPAddress, IPv4Address, IPv6Address};

    #[test]
    fn authority() {
        let test_cases: &[(&str, (&str, &str))] = &[
            ("", ("", "")),
            ("host", ("host", "")),
            ("host:", ("host", ":")),
            ("host:80", ("host", ":80")),
            ("host:port", ("host", ":port")),
            // A host that is not bracketed ends at its first ':' char.
            ("a:b:80", ("a", ":b:80")),
            ("host:80:80", ("host", ":80:80")),
            // The ':' chars of a bracketed host are not port separators.
            ("[::1]", ("[::1]", "")),
            ("[::1]:", ("[::1]", ":")),
            ("[::1]:80", ("[::1]", ":80")),
            ("[host:port]", ("[host:port]", "")),
            // The bracketed host ends at its ']' char, so a bad port is still the port.
            ("[::1]:80]", ("[::1]", ":80]")),
            ("[::1]:x]", ("[::1]", ":x]")),
            // A ']' char that is not followed by the port or the end does not end the host.
            ("[host:port", ("[host", ":port")),
            ("[host:port]80", ("[host", ":port]80")),
            ("[::1]]", ("[", "::1]]")),
        ];
        for (authority, expected) in test_cases {
            let result: (&str, &str) = split_authority(authority);
            assert_eq!(result, *expected, "authority={}", authority);
        }
    }

    #[test]
    fn host() {
        let test_cases: &[(&str, Result<Option<IPAddress>, Error>)] = &[
            ("", Err(InvalidHost)),
            ("[::1", Err(InvalidHost)),
            ("[127.0.0.1]", Err(InvalidHost)),
            ("[::1]", Ok(Some(IPv6Address::LOCALHOST.to_ip()))),
            ("!", Err(InvalidHost)),
            ("127.0.0.1", Ok(Some(IPv4Address::LOCALHOST.to_ip()))),
            ("localhost", Ok(None)),
            // An IPv4 address has four decimal parts without leading zeros.
            // Browsers read the octal & short forms as other hosts, so they are rejected.
            ("010.0.0.1", Err(InvalidHost)),
            ("127.0.0.01", Err(InvalidHost)),
            ("0177.0.0.1", Err(InvalidHost)),
            ("127.1", Err(InvalidHost)),
            // An IPv6 zone & an IPvFuture literal are not supported.
            ("[fe80::1%25eth0]", Err(InvalidHost)),
            ("[v1.x]", Err(InvalidHost)),
            // The final label of a domain name cannot be all-numeric.
            ("256.0.0.1", Err(InvalidHost)),
            ("999.1.1.1", Err(InvalidHost)),
            ("9999.com", Ok(None)),
            ("LocalHost", Ok(None)),
            ("Local!Host", Err(InvalidHost)),
            // The `xn--` ACE prefix has consecutive hyphens, which are valid in a domain name.
            ("xn--bcher-kva.example", Ok(None)),
            // Underscores are valid in a domain name.
            ("my_service", Ok(None)),
            ("_sip._tcp.example.com", Ok(None)),
            // The final label of a domain name cannot be a hex number.
            ("0x7f000001", Err(InvalidHost)),
            ("127.0.0.0x1", Err(InvalidHost)),
            ("example.0X7F", Err(InvalidHost)),
            ("example.0x", Err(InvalidHost)),
            ("0x7f.com", Ok(None)),
            ("example.0xyz", Ok(None)),
            // A trailing dot is rejected rather than removed.
            ("example.com.", Err(InvalidHost)),
            ("localhost.", Err(InvalidHost)),
            (".", Err(InvalidHost)),
        ];
        for (host, expected) in test_cases {
            let result: Result<Option<IPAddress>, Error> = parse_host(host);
            assert_eq!(result, *expected, "host={}", host);
        }
    }
}
