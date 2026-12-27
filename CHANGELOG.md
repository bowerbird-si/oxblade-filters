# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.6.0] - 2026-12-27

Requires `oxblade` 0.9 (was 0.8), `laravel-rust` 0.7 (was 0.5) and, with the `purifier` and `laravel-purifier` features, `laravel-rust-purifier` and `laravel-rust-purifier-core` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `oxblade` 0.9 (was 0.8) and `laravel-rust` 0.7 (was 0.5).
- **Breaking:** the `purifier` feature requires `laravel-rust-purifier-core` 0.5 (was 0.4), and `laravel-purifier` requires `laravel-rust-purifier` 0.5 (was 0.4).

### Migration from 0.5
Update your dependencies in `Cargo.toml`. With the `purifier` or `laravel-purifier` feature, update `laravel-rust-purifier` and `laravel-rust-purifier-core` to `"0.5"` as well.
Before:

```toml
[dependencies]
oxblade = "0.8"
laravel-rust = "0.5"
oxblade-filters = "0.5"
```

After:

```toml
[dependencies]
oxblade = "0.9"
laravel-rust = "0.7"
oxblade-filters = "0.6"
```

## [0.5.0] - 2026-12-23

Requires `oxblade` 0.8 (was 0.7), `laravel-rust` 0.5 (was 0.4) and, with the `purifier` and `laravel-purifier` features, `laravel-rust-purifier` and `laravel-rust-purifier-core` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `oxblade` 0.8 (was 0.7) and `laravel-rust` 0.5 (was 0.4).
- **Breaking:** the `purifier` feature requires `laravel-rust-purifier-core` 0.4 (was 0.3), and `laravel-purifier` requires `laravel-rust-purifier` 0.4 (was 0.3).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The install commands and requirement lines in the README and the guides name the current versions.

### Migration from 0.4

Update your dependencies in `Cargo.toml`. With the `purifier` or `laravel-purifier` feature, update `laravel-rust-purifier` and `laravel-rust-purifier-core` to `"0.4"` as well.

Before:

```toml
[dependencies]
oxblade = "0.7"
laravel-rust = "0.4"
oxblade-filters = "0.4"
```

After:

```toml
[dependencies]
oxblade = "0.8"
laravel-rust = "0.5"
oxblade-filters = "0.5"
```

## [0.4.0] - 2026-12-17

Requires `oxblade` 0.7 (was 0.6) and `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `oxblade` 0.7 (was 0.6) and `laravel-rust` 0.4 (was 0.3).

### Migration from 0.3

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
oxblade = "0.6"
laravel-rust = "0.3"
oxblade-filters = "0.3"
```

After:

```toml
[dependencies]
oxblade = "0.7"
laravel-rust = "0.4"
oxblade-filters = "0.4"
```


## [0.3.0] - 2026-12-14

### Added

- Opt-in `purifier` feature and `purify` echo filter for sanitizing rich HTML with a default or named
  policy. Sanitization errors and invalid profile arguments fail the render.
- `laravel-purifier` feature to use the container's configured purifier for Blade views.
- Documentation for configuring policies and placing sanitized fragments in HTML element bodies.

### Changed

- Upgrade the package kit to 0.3.21.

### Upgrade from 0.2

Bump `oxblade-filters` to `"0.3"`. Keep your current feature flags. To add HTML purification,
enable `purifier` for standalone Blade or `laravel-purifier` with `PurifierServiceProvider` for
a container-configured policy.

## [0.2.1] - 2026-12-12

### Fixed

- Allow custom filters named `if`, `match`, `as`, `in` and `else` in pipe chains.
- Keep PHP fixture checks outside the packaged crate so its unit tests compile after packaging.
- Verify lowered pipe calls and distinguish filter error variants in parity tests.
- Upgrade the package kit to 0.3.20.

## [0.2.0] - 2026-12-11

Requires `oxblade` 0.6, and with the `laravel` feature requires `oxblade-laravel` 0.6 and `laravel-rust` 0.3.

### Changed

- **Breaking:** requires `oxblade` 0.6, `oxblade-laravel` 0.6 and `laravel-rust` 0.3 (were 0.5, 0.5 and 0.2).

### Migration from 0.1

Update the dependencies in `Cargo.toml`. Keep any existing feature flags (such as `features = ["laravel"]`):

Before

```toml
[dependencies]
oxblade = "0.5"
oxblade-filters = "0.1"
```

After

```toml
[dependencies]
oxblade = "0.6"
oxblade-filters = "0.2"
```

Applications using the `laravel` feature must also upgrade `laravel-rust` to `0.3` and `oxblade-laravel` to `0.6`. No changes to filter registration, templates or `FiltersServiceProvider` are needed.

## [0.1.0] - 2026-12-10

### Added

- Pipe filters inside escaped echoes, `{{ name | trim | ucfirst }}`, for oxblade 0.5.
- The seven built-ins of PHP's `BladeFilters`: `currency`, `date`, `trim`, `substr`, `ucfirst`, `lcfirst`
  and `reverse`.
- The 83 `Str` methods that read their value as filters, through the engine's `str::` functions.
- `Filters`, with the custom filters a template can name: `register`, `extend`, `clear`, `contains` and
  `apply`, which is PHP's `Macroable` API.
- `pipe::rewrite`, the transform of one echo's source, and `php::text`, `php::truthy` and `php::integer`,
  PHP's conversions for the values a custom filter receives.
- `blade::register` for an oxblade environment, and `FiltersServiceProvider` behind the `laravel` feature
  for a Laravel for Rust application.
- 546 fixtures from conedevelopment/blade-filters 1.2.0 on Laravel 12.75, the recorded differences from
  PHP, and fuzz targets for the pipe parser and the date reader.
