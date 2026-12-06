#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, doc(auto_cfg))]
#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub use address;

pub use parse::*;
pub use parts::*;
pub use web_url::*;

mod parse;
mod parts;
mod web_url;

#[cfg(feature = "serde")]
mod serde;
