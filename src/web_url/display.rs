use crate::WebUrl;
use core::fmt::{Debug, Display, Formatter};

impl Debug for WebUrl {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        Debug::fmt(self.url.as_str(), f)
    }
}

impl Display for WebUrl {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.pad(self.url.as_str())
    }
}

#[cfg(test)]
mod tests {
    use crate::WebUrl;
    use std::format;
    use std::str::FromStr;
    use std::string::ToString;

    #[test]
    fn display() {
        let url: WebUrl = WebUrl::from_str("https://example.com/path?query=1#frag").unwrap();
        assert_eq!(url.to_string(), "https://example.com/path?query=1#frag");

        // The display is padded like a string.
        let url: WebUrl = WebUrl::from_str("http://h/").unwrap();
        assert_eq!(format!("{:>11}|", url), "  http://h/|");
        assert_eq!(format!("{:<11}|", url), "http://h/  |");
    }

    #[test]
    fn debug() {
        let url: WebUrl = WebUrl::from_str("http://h/p?q#f").unwrap();
        assert_eq!(format!("{:?}", url), "\"http://h/p?q#f\"");
    }
}
