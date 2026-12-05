//! Rust port of conedevelopment/blade-filters: pipe filters inside Blade echoes, such as {{ $name | upper }}, with built-in and custom filters, for oxblade.
//!
//! Upstream: <https://github.com/conedevelopment/blade-filters>
//!
//! ```
//! assert_eq!(oxblade_filters::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!oxblade_filters::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
