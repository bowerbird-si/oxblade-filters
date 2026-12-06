//! Rust port of conedevelopment/blade-filters: pipe filters inside Blade echoes, such as {{ name | upper }},
//! with built-in and custom filters, for oxblade.
//!
//! Upstream: <https://github.com/conedevelopment/blade-filters>

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod error;
pub mod pipe;

pub use error::{Error, Result};

/// The version of this crate.
///
/// ```
/// assert!(!oxblade_filters::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
