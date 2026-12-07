#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, doc(auto_cfg))]
#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub use address;

pub use error::*;
pub use parts::*;
pub use web_url::*;

mod error;
mod parts;
mod web_url;

mod parse;

#[cfg(feature = "serde")]
mod serde;
