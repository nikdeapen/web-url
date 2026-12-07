use crate::WebUrl;
use crate::parse::{CanonicalHost, Parts, PrePath, make_octets_uppercase};
use crate::web_url::{Offsets, Part};
use address::IPAddress;
use alloc::string::String;

/// Finalizes the web-based URL from the `parts`, making the letter case of the `url` normalized.
///
/// # Safety
/// - The `parts` must be from `Parts::parse` of the URL that the `url` was normalized from.
/// - The `url` must be normalized apart from its letter case.
pub(crate) unsafe fn finalize_web_url_unchecked(mut url: String, parts: Parts) -> WebUrl {
    let pre_path: PrePath = parts.pre_path;
    pre_path.make_lowercase(url.as_mut_str());

    let offsets: Offsets = parts.offsets();
    if parts.path_plus.has_lowercase_octet {
        let path_start: usize = offsets.range(Part::Path).start;
        make_octets_uppercase(&mut url[path_start..]);
    }

    let ip: Option<IPAddress> = pre_path.ip.as_ref().map(CanonicalHost::ip);
    unsafe { WebUrl::new_unchecked(url, offsets, ip, pre_path.port) }
}
