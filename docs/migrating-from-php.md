# Migrating from PHP

This page lists what conedevelopment/blade-filters offers in PHP, its equivalent here, and what to change in a template you move to oxblade.

## PHP and Rust side by side

Chained pipe filters keep the same syntax across PHP Blade and oxblade, dropping `$` on variables:

```blade
{{-- PHP Blade (conedevelopment/blade-filters) --}}
{{ $name | trim | upper | limit:20 }}
```

```blade
{{-- oxblade (oxblade-filters) --}}
{{ name | trim | upper | limit:20 }}
```

| PHP | Rust |
| --- | --- |
| `{{ $name \| trim \| upper }}` in a Blade view | The same in an oxblade view (`.blade.html`), with `name` for `$name` |
| `composer require conedevelopment/blade-filters` | `oxblade_filters::blade::register(Environment::builder(views), Arc::new(Filters::new()))` (see [Getting started](getting-started.md)) |
| Laravel discovers `BladeFiltersServiceProvider` | `providers.add(FiltersServiceProvider::new(filters))` next to `BladeServiceProvider` (see [Laravel for Rust](laravel.md)) |
| `BladeFilters::currency($value, $currency, $left)` | `oxblade_filters::filters::currency(&value, &[…])`; the other six built-ins are there too |
| `BladeFilters::macro('exclaim', fn ($value) => …)` | `filters.register("exclaim", \|value, args\| …)` |
| `BladeFilters::hasMacro('exclaim')` | `filters.contains("exclaim")` |
| `BladeFilters::mixin($mixin, $replace)` | `filters.extend(&other, $replace)` |
| `BladeFilters::flushMacros()` | `filters.clear()` |
| `BladeFilters::__callStatic('slug', [$value])` | `filters.apply("slug", &value, &args)` |
| `Str::macro('shout', fn ($value) => …)` | `filters.register("shout", \|value, args\| …)`: a `Str` macro is a custom filter here |
| `BladeFiltersCompiler::compile($template)` | `oxblade_filters::pipe::rewrite($echo)` on the source of one echo |
| `MissingBladeFilterException` | an `oxblade::error::Error` of kind `Render`, whose message is the filter's name |
| `BladeFilters::__baseCallStatic`, `BladeFilters::__call` | No equivalent: `Filters::apply` has one resolution |

`Filters::register` reserves built-in names and returns `Error::ReservedFilter` if you try to use one.
The crate's parity tests cover 546 cases. See the [parity table](../README.md#php-parity).

## Pipe expressions

- A filtered echo may span multiple lines. Parentheses, brackets, closure parameters, quoted
  strings and comments use oxblade's expression syntax.
- Put a value before the first pipe and a literal filter name after each pipe. For example,
  `{{ x | trim }}` applies the filter named `trim`.
- Use a single colon before the arguments, commas between them, and omit the colon for a filter
  without arguments. `{{ 'abc' | substr:0,2 }}` prints `ab`.
- Write `||` for logical or. Compute bitwise operations before passing the result to the view.
- Use ASCII spaces around a pipe. U+00A0 before a name produces `a filter name is expected after |`.
- Within component tags, put filtered echoes in interpolated attributes such as
  `title="{{ 'a b' | slug }}"`. Use expressions such as `str::slug('a b')` in bound attributes and
  directive arguments.
- Use `{{ … }}` for filtered echoes. Raw echoes require trusted HTML. See [Security](security.md).

## Filter output

- **`reverse`** reverses Unicode code points. `{{ 'ábc' | reverse }}` prints `cbá`.
- **`date`** formats in UTC. Relative dates and invalid calendar dates give the epoch,
  `1970-01-01`. Compute relative dates before rendering.
- **`hasMacro`** prints `1` for the name of a custom filter registered on `Filters`, and an empty
  string for an unregistered name or a non-string value.
- **`fromBase64`** returns text. An invalid UTF-8 result fails the render.
- **`Str` names** support camelCase and snake_case. The filter value still comes first, so
  `{{ 'foo*' | is:'foobar' }}` tests the pattern. Methods such as `random`, `uuid` and
  `flushMacros` produce a missing-filter error. Custom filters are registered in application code.
- **`markdown`** returns text that the echo escapes. Enable [`purify`](filters.md#purifying-html)
  to sanitize rich HTML for an element body.
