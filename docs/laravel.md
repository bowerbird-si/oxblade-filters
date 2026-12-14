# Laravel for Rust

This page shows how to register pipe filters in a Laravel for Rust application, so that every view can use them and `blade:check` checks them.

## The provider

Turn on the `laravel` feature:

```toml
[dependencies]
oxblade-filters = { version = "0.3", features = ["laravel"] }
oxblade-laravel = "0.6"
laravel-rust = { version = "0.3", default-features = false }
```

Add `FiltersServiceProvider` next to `BladeServiceProvider`. Laravel for Rust has no package discovery,
so the application lists the provider itself:

```rust
use oxblade_filters::{Filters, FiltersServiceProvider};
use oxblade_laravel::{BladeEngine, BladeServiceProvider};

let app = laravel::Application::configure()
    .with_providers(|providers| {
        providers.add(FiltersServiceProvider::new(Filters::new()));
        providers.add(BladeServiceProvider::new(|_| BladeEngine::new()));
    })
    .create();
```

Every `.blade.html` view can then use pipe filters:

```blade
Hello, {{ '  jane ' | trim | ucfirst }}, you owe {{ price | currency:'EUR' }}.
```

```html
Hello, Jane, you owe EUR 17.99.
```

## Custom filters

Register the application's own filters on the provider, with `filter`, which takes the same function as
[`Filters::register`](filters.md#custom-filters):

```rust
use oxblade::value::Value;
use oxblade_filters::{php, FiltersServiceProvider};

let provider = FiltersServiceProvider::new(oxblade_filters::Filters::new())
    .filter("shout", |value: &Value, _: &[Value]| {
        Ok(Value::string(format!("{}!", php::text(value)?.to_uppercase())))
    })
    .unwrap();
```

The filters are registered when the application boots, so they are available in every view, as a macro
does that `BladeFilters::macro` registers in a provider's boot hook. `filter` returns the provider, so
several calls chain; it fails with `Error::ReservedFilter` for the name of a built-in.

## HTML purification

Enable `laravel-purifier` to use the purifier resolved from your Laravel application's container.
This feature enables both `laravel` and `purifier`.

```toml
oxblade-filters = { version = "0.3", features = ["laravel-purifier"] }
laravel-rust-purifier = "0.2.1"
```

Add `laravel_rust_purifier::PurifierServiceProvider` alongside `FiltersServiceProvider` and
`BladeServiceProvider`. Supply a typed `laravel_rust_purifier::PurifierConfig` through the application's
`with_config` to configure the default policy and named profiles.

```blade
<div>{{ body | purify }}</div>
<div>{{ comment | purify:'comments' }}</div>
```

The second echo requires a configured `comments` profile. An invalid `PurifierConfig` aborts
application boot when `PurifierServiceProvider` initializes; if the `Purifier` binding is absent or
unavailable at render time, `purify` fails closed with a render error. To use the packaged
standalone sanitizer within Laravel, enable `laravel` and `purifier` without `laravel-purifier`.
See [HTML purification and output contexts](security.md#html-purification).

## The checker

`cargo run -- blade:check` checks the templates with the filters registered, and accepts a filtered echo.

## Reserved names

The provider registers two helpers, `oxblade_filters::pipe` and `oxblade_filters::echo`. Application
code that registers a helper of one of these names after the provider's registration replaces the
package's own, and filtered echoes then print whatever that helper returns. Leave the two names to the
package.
