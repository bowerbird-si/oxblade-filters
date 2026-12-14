//! Rust port of conedevelopment/blade-filters: pipe filters inside Blade echoes, such as `{{ name | upper }}`,
//! with built-in and custom filters, for oxblade.
//!
//! A regular echo may carry a chain of filters after its value: `{{ ' john ' | trim | ucfirst }}` prints
//! `John`. The chain is read at compile time and lowered to calls of two helpers, which run the filters at
//! render time. A filter name resolves to one of the seven built-ins, to a custom filter registered on
//! [`Filters`], or to a `Str` method the engine provides, in that order.
//!
//! Enable `purifier` to sanitize rich HTML in an element body with `{{ body | purify }}`.
//! Enable `laravel-purifier` to use the purifier service configured in a Laravel application.
//!
//! Upstream: <https://github.com/conedevelopment/blade-filters>

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod error;
pub mod pipe;

#[cfg(feature = "blade")]
pub mod blade;
#[cfg(feature = "blade")]
pub mod filters;
#[cfg(feature = "blade")]
pub mod php;

#[cfg(feature = "laravel")]
pub use laravel::FiltersServiceProvider;
#[cfg(feature = "blade")]
pub use registry::{CustomFilter, Filters};

pub use error::{Error, Result};
pub use pipe::rewrite;

#[cfg(feature = "laravel")]
mod laravel;
#[cfg(feature = "purifier")]
mod purifier;
#[cfg(feature = "blade")]
mod registry;

#[cfg(feature = "blade")]
mod dates;
#[cfg(feature = "blade")]
mod str_filters;
#[cfg(feature = "blade")]
mod value;
