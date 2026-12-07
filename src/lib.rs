#![doc = include_str!("../README.md")]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, doc(auto_cfg))]
#![no_std]

extern crate alloc;

#[cfg(test)]
extern crate std;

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
