use crate::web_url::Part;
use crate::{WebUrl, parse};

impl WebUrl {
    //! Port

    /// Gets the optional port.
    ///
    /// - This is the port as written in the URL, so `http://host/` has no port.
    /// - A default port is never removed by the parse, so `http://host:80/` has the port `80`.
    #[must_use]
    pub const fn port(&self) -> Option<u16> {
        self.port
    }

    /// Gets the port, or the default port of the scheme if the URL has no port.
    ///
    /// This is `None` if the URL has no port & the scheme is not known.
    #[must_use]
    pub const fn port_or_default(&self) -> Option<u16> {
        match self.port {
            Some(port) => Some(port),
            None => self.scheme().default_port(),
        }
    }
}

impl WebUrl {
    //! Port Mutation

    /// Sets the optional `port`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`. The URL is left unmodified.
    pub fn set_port<P: Into<Option<u16>>>(&mut self, port: P) {
        let port: Option<u16> = port.into();
        let canonical: parse::CanonicalPort;
        let insert: &str = match port {
            Some(port) => {
                canonical = parse::CanonicalPort::new(port);
                canonical.as_str()
            }
            None => "",
        };

        // The port is written with its ':' & without leading zeros, which is the normalized form.
        // A URL with no port has no ':' either.
        unsafe { self.splice_unchecked(Part::Port, insert) };
        self.port = port;

        debug_assert!(self.is_consistent());
    }

    /// Sets the optional `port`.
    ///
    /// # Panics
    /// Panics if the resulting URL would exceed `WebUrl::MAX_LEN`.
    pub fn with_port<P: Into<Option<u16>>>(mut self, port: P) -> Self {
        self.set_port(port);
        self
    }

    /// Removes the port if it is the default port of the scheme & gets if it was removed.
    ///
    /// - A URL with no port or with a scheme that is not known is left unmodified.
    /// - The port is not kept removed, so a later mutation can set the default port again.
    pub fn remove_default_port(&mut self) -> bool {
        let remove: bool = self.port.is_some() && self.port == self.scheme().default_port();
        if remove {
            self.set_port(None);
        }
        remove
    }

    /// Removes the port if it is the default port of the scheme.
    pub fn without_default_port(mut self) -> Self {
        self.remove_default_port();
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::WebUrl;
    use std::str::FromStr;

    #[test]
    fn port() {
        let url: WebUrl = WebUrl::from_str("https://example.com:8080").unwrap();
        assert_eq!(url.port(), Some(8080));

        let url: WebUrl = WebUrl::from_str("https://example.com").unwrap();
        assert_eq!(url.port(), None);
    }

    #[test]
    fn set_port() {
        // The port changes length, so the path, query, & fragment offsets must shift with it.
        let test_cases: &[(&str, Option<u16>, &str)] = &[
            ("http://host/p?q#f", Some(8080), "http://host:8080/p?q#f"),
            ("http://host:80/p?q#f", Some(443), "http://host:443/p?q#f"),
            ("http://host:80/p?q#f", None, "http://host/p?q#f"),
            ("http://host/p", None, "http://host/p"),
            ("http://host/p", Some(0), "http://host:0/p"),
            ("http://host:1/p", Some(65535), "http://host:65535/p"),
            ("http://[::1]/p", Some(80), "http://[::1]:80/p"),
        ];
        for (input, port, expected) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            url.set_port(*port);
            assert_eq!(url.as_str(), *expected, "input={}", input);
            assert_eq!(url.port(), *port, "input={}", input);
        }
    }

    #[test]
    fn with_port() {
        let url: WebUrl = WebUrl::from_str("https://example.com/p")
            .unwrap()
            .with_port(8080);
        assert_eq!(url.as_str(), "https://example.com:8080/p");

        let url: WebUrl = url.with_port(None);
        assert_eq!(url.as_str(), "https://example.com/p");
    }

    #[test]
    fn port_or_default() {
        let test_cases: &[(&str, Option<u16>)] = &[
            ("http://host/", Some(80)),
            ("https://host/", Some(443)),
            ("ws://host/", Some(80)),
            ("wss://host/", Some(443)),
            ("ftp://host/", Some(21)),
            // The port of the URL comes before the default port of the scheme.
            ("http://host:8080/", Some(8080)),
            ("https://host:80/", Some(80)),
            ("http://host:0/", Some(0)),
            // A scheme that is not known has no default port.
            ("custom://host/", None),
            ("custom://host:9/", Some(9)),
        ];
        for (input, expected) in test_cases {
            let url: WebUrl = WebUrl::from_str(input).unwrap();
            assert_eq!(url.port_or_default(), *expected, "input={}", input);
        }
    }

    #[test]
    fn remove_default_port() {
        // (input, expected, removed)
        let test_cases: &[(&str, &str, bool)] = &[
            ("http://host:80/p?q#f", "http://host/p?q#f", true),
            ("https://host:443/p?q#f", "https://host/p?q#f", true),
            ("ws://host:80/p", "ws://host/p", true),
            ("wss://host:443/p", "wss://host/p", true),
            ("ftp://host:21/p", "ftp://host/p", true),
            ("http://[::1]:80/p", "http://[::1]/p", true),
            // The parse normalizes the scheme & the port, so these have the default port too.
            ("HTTP://host:0080/p", "http://host/p", true),
            // The default port of another scheme is kept.
            ("http://host:443/p", "http://host:443/p", false),
            ("https://host:80/p", "https://host:80/p", false),
            // A URL with no port is left unmodified.
            ("http://host/p", "http://host/p", false),
            // A scheme that is not known has no default port.
            ("custom://host:80/p", "custom://host:80/p", false),
            ("custom://host/p", "custom://host/p", false),
        ];
        for (input, expected, removed) in test_cases {
            let mut url: WebUrl = WebUrl::from_str(input).unwrap();
            let port_or_default: Option<u16> = url.port_or_default();

            let result: bool = url.remove_default_port();
            assert_eq!(result, *removed, "input={}", input);
            assert_eq!(url.as_str(), *expected, "input={}", input);

            let expected: WebUrl = WebUrl::from_str(expected).unwrap();
            assert_eq!(url.port(), expected.port(), "input={}", input);

            // The removal never changes the port that the URL connects to.
            assert_eq!(url.port_or_default(), port_or_default, "input={}", input);
        }
    }

    #[test]
    fn without_default_port() {
        let explicit: WebUrl = WebUrl::from_str("http://host:80/p").unwrap();
        let implicit: WebUrl = WebUrl::from_str("http://host/p").unwrap();
        assert_ne!(explicit, implicit);

        // Equality is still by the URL string, which the removal makes the same.
        let explicit: WebUrl = explicit.without_default_port();
        assert_eq!(explicit, implicit);
        assert_eq!(explicit, implicit.clone().without_default_port());

        // The port is not kept removed.
        let explicit: WebUrl = explicit.with_port(80);
        assert_eq!(explicit.as_str(), "http://host:80/p");
        assert_ne!(explicit, implicit);
    }
}
