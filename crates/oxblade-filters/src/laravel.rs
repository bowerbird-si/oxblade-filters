//! Register pipe filters from a Laravel for Rust service provider.

use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::foundation::ServiceProvider;
use oxblade::value::Value;
use oxblade_laravel::register_blade_extensions;

use crate::{Filters, blade};

/// A service provider that registers pipe filters on the application's Blade engine.
///
/// Add it next to `BladeServiceProvider`. Filters registered on the [`Filters`] it holds are available in
/// every view of the application, as `BladeFilters::macro` makes a macro available when it is registered in
/// a provider's boot hook.
///
/// ```
/// use oxblade::value::Value;
/// use oxblade_filters::{Filters, FiltersServiceProvider};
///
/// let provider = FiltersServiceProvider::new(Filters::new())
///     .filter("shout", |value, _| {
///         Ok(Value::string(format!("{}!", oxblade_filters::php::text(value)?)))
///     })
///     .unwrap();
/// ```
#[derive(Clone)]
pub struct FiltersServiceProvider {
    filters: Arc<Filters>,
}

impl FiltersServiceProvider {
    /// A provider for a registry of custom filters.
    pub fn new(filters: Filters) -> Self {
        Self {
            filters: Arc::new(filters),
        }
    }

    /// Adds a custom filter to the provider's registry.
    ///
    /// The error is [`crate::Error::ReservedFilter`] for a built-in's name.
    pub fn filter<F>(self, name: impl Into<String>, filter: F) -> crate::Result<Self>
    where
        F: for<'a, 'v> Fn(&'a Value<'v>, &'a [Value<'v>]) -> crate::Result<Value<'v>> + Send + Sync + 'static,
    {
        let mut filters = (*self.filters).clone();
        filters.register(name, filter)?;
        Ok(Self::new(filters))
    }
}

impl ServiceProvider for FiltersServiceProvider {
    fn config(&self, config: &mut Config, _: &Env) {
        let filters = Arc::clone(&self.filters);
        register_blade_extensions(config, move |blade, _| {
            blade::register(blade, Arc::clone(&filters))
        });
    }
}
