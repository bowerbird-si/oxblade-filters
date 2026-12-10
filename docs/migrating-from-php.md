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
| `{{ $name | trim \| upper }}` in a Blade view | The same in an oxblade view (`.blade.html`), with `name` for `$name` |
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

`Filters::register` refuses the name of a built-in with `Error::ReservedFilter`, where PHP defines the
macro and never runs it. Templates render the same.

Apart from the differences below, the output is the same as PHP's. The crate's tests compare it with
output that PHP itself renders, on 546 cases.

## What to change in a template

Each of these is a deliberate difference. The PHP package reads the pipe chain with four regular
expressions; the port reads the echo the way the engine does.

### Templates that fail in PHP and work here

You can leave these as they are:

- an echo that spans lines: `{{\n 'a b'\n | slug\n}}` is filtered here;
- parentheses in the arguments: `{{ 'abcdef' | substr:(1 + 1), (1 * 2) }}` prints `cd`;
- a pipe inside a string with an escaped quote: `{{ 'a|b\'c' | trim }}` keeps the string whole;
- a closure in the value: `{{ items.filter(\|row\| row.on).len() \| upper }}` filters the length;
- `}}` inside a string: `{{ '}}' \| upper }}` filters the string;
- a filter in a component tag's attribute: `<x-alert title="{{ 'a b' \| slug }}" />` filters it, where
  PHP leaves it alone and then fails on the filter's name.
- a `Str` method written in snake_case: `{{ 'apples.are.good' | after_last:'.' }}` prints `good` here,
  where PHP throws `MissingBladeFilterException` for `after_last`.

If PHP printed something else for one of these, compare the two outputs before you move the template.

### Templates that work in PHP and fail here

Change these:

- **`substr:0:2`**: PHP keeps `0` and drops the rest. Write `substr:0,2` for a start and a length.
- **`substr:start:0`**: PHP evaluates `start` as a constant. Write `substr:0`.
- **`trim:`**: PHP runs the filter without arguments. Write `trim`.
- **`{{ $name \| \| upper }}`**: PHP drops the empty filter. Write `{{ $name \| upper }}`.
- **`{{ \| upper }}`, `{{ 'a' \| }}`, `{{ 'a' \| 1 }}`, `{{ 'a' \| 'upper' }}`, `{{ 'a' \| 0 }}`**: PHP
  drops the empty or `0` piece and fails when the view renders. Remove the extra pipe or write the name.
- **`{{ $x \| $y }}`**: PHP calls the filter whose name is in `$y`. Write the name: `{{ $x \| trim }}`.
- **`{{ $a \|\| $b \| upper }}`**: PHP makes two filters of it. Here `||` is the logical or and the
  filter runs on its result.
- **`{{ (1 \| 6) \| upper }}`**: the Rust dialect has no bitwise `|`. Compute it before the render.
- **`:title="{{ 'a b' \| slug }}"`**: a bound attribute is not an echo, here or in PHP. Write
  `title="{{ 'a b' \| slug }}"`.
- **`@include('partial', ['k' => '{{ 'a' \| upper }}'])`**: directive arguments are opaque to the
  engine, so the echo is passed on as text, and a pipe in an argument is rejected. Call the engine's
  function instead: `@include('partial', { 'k': str::upper('a') })`.
- **`{{{ 'a' \| upper }}}`**: the engine has no legacy echoes. Write `{{ 'a' \| upper }}`.
- **`{!! '<b>a</b>' !!}`**: the engine prints only trusted HTML from a raw echo. See [Security](security.md).

### Values that print differently

- **`reverse`** reverses code points here. `'ábc'` prints `cbá`; PHP's `strrev` prints `cb` and two
  replacement characters.
- **`date`** gives the epoch, `1970-01-01`, for a relative part such as `+1 day`, which needs the
  current time, and for a date outside the calendar, such as `1999-02-31`. Compute the date before the
  render. The port formats in UTC; PHP formats in the application's timezone.
- **`random`, `uuid`, `flushMacros`** and the other `Str` methods that make a value or change state are
  not filters here: the render fails with a missing filter whose help says why.
- **`{{ ['a'] \| hasMacro }}`** prints nothing here, where PHP fails on the list.
- **`fromBase64`** of bytes that are not UTF-8 fails here. PHP returns the bytes, and the echo shows a
  replacement character for each one.
- **`{{ 'shout' | hasMacro }}`** prints `1` here for a filter that is a `Str` macro in PHP, because here
  it is a custom filter. PHP's `hasMacro` does not see a `Str` macro.

## Traps

- **A no-break space is not a space.** `{{ 'a' | upper }}` with U+00A0 between the pipe and the name
  fails with `a filter name is expected after |`. Replace it with a space.
- **The value is always the first argument of a `Str` method.** `{{ 'foobar' | is:'foo*' }}` prints
  nothing: PHP calls `Str::is('foobar', 'foo*')` too, with the pattern first. Write
  `{{ 'foo*' | is:'foobar' }}` to test the pattern.
- **`markdown` returns HTML that the echo escapes**, as `e()` does in PHP. To render it, sanitize it
  first and pass it as trusted HTML.
