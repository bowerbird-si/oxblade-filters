//! The opt-in HTML fragment filter.

use std::{
    borrow::Cow,
    sync::{Arc, LazyLock},
};

use laravel_rust_purifier_core::{PolicySelector, Purifier, PurifierConfig, PurifierError};
use oxblade::value::Value;

use crate::{Error, Filters, Result, value};

#[cfg(feature = "laravel-purifier")]
#[derive(Clone, Default)]
pub(crate) struct ContainerPurifier(
    pub(crate) Arc<std::sync::OnceLock<laravel::Result<Arc<laravel_rust_purifier::Purifier>>>>,
);

#[derive(Clone, Default)]
pub(crate) enum Sanitizer {
    #[default]
    Packaged,
    Configured(Arc<Purifier>),
    #[cfg(feature = "laravel-purifier")]
    Container(ContainerPurifier),
}

impl Filters {
    /// Set the sanitizer used by `purify` in a standalone registry.
    ///
    /// Like PHP's `Purifier::clean`, the filter cleans an HTML fragment under the default policy
    /// or a named profile. Use the result only in an HTML element body.
    ///
    /// ```
    /// use laravel_rust_purifier_core::{Purifier, PurifierConfig};
    /// use oxblade::value::Value;
    /// use oxblade_filters::Filters;
    ///
    /// let purifier = Purifier::new(Some(PurifierConfig::default()))?;
    /// let filters = Filters::new().with_purifier(purifier);
    /// let cleaned = filters.apply("purify", &Value::string("<b>Hello</b>"), &[])?;
    /// assert!(matches!(cleaned, Value::Html(_)));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn with_purifier(mut self, purifier: Purifier) -> Self {
        self.purifier = Sanitizer::Configured(Arc::new(purifier));
        self
    }
}

impl Sanitizer {
    pub(crate) fn apply<'v>(&self, input: &Value<'v>, args: &[Value<'v>]) -> Result<Value<'v>> {
        let profile = match args {
            [] => None,
            [arg] => match arg.scalar() {
                Value::Str(name) => Some(name),
                _ => return Err(filter_error("the profile must be a string")),
            },
            _ => return Err(filter_error("expected at most one profile argument")),
        };
        let input = value::text(input).map_err(|fault| filter_error(fault.0))?;
        let purifier = self.get()?;
        let selector = match profile {
            Some(name) if !name.is_empty() && purifier.has_profile(&name) => {
                Some(PolicySelector::Profile(name.into_owned()))
            }
            Some(name) => return Err(filter_error(format!("unknown profile {name:?}"))),
            None => None,
        };
        let cleaned = purifier
            .clean(&input, selector.as_ref())
            .map_err(|error| filter_error(error.to_string()))?;
        Ok(Value::Html(Cow::Owned(cleaned)))
    }

    fn get(&self) -> Result<&Purifier> {
        static DEFAULT: LazyLock<Result<Purifier, PurifierError>> =
            LazyLock::new(|| Purifier::new(Some(PurifierConfig::default())));
        match self {
            Self::Packaged => DEFAULT.as_ref().map_err(|error| filter_error(error.to_string())),
            Self::Configured(purifier) => Ok(purifier),
            #[cfg(feature = "laravel-purifier")]
            Self::Container(slot) => match slot.0.get() {
                Some(Ok(purifier)) => Ok(purifier.get_instance()),
                Some(Err(error)) => Err(filter_error(format!(
                    "could not resolve Laravel's Purifier service ({error}). Register PurifierServiceProvider and check its configuration."
                ))),
                None => Err(filter_error("the Laravel Purifier service has not been resolved")),
            },
        }
    }
}

fn filter_error(message: impl Into<String>) -> Error {
    Error::Argument {
        filter: "purify".into(),
        message: message.into(),
    }
}
