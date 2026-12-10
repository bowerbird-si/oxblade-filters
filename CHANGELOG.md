# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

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
