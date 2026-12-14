# Troubleshooting

Diagnose an echo that fails to compile, a filter that is not found, a value a filter cannot read, and a date that prints 1970.

## Error reference

The crate's errors are `oxblade_filters::Error`. Through the engine they arrive as an
`oxblade::error::Error`, whose `kind` is the phase that failed and whose `message` is the variant's text,
followed by the position.

| Error | Engine kind | Message | Cause | Fix |
| --- | --- | --- | --- | --- |
| `Error::Syntax { message, offset }` | `Syntax` | `a value is expected before \|` | The echo starts with a filter pipe: `\| upper` | Write a value before the first pipe |
| `Error::Syntax` | `Syntax` | `a filter name is expected after \|` | A trailing pipe, two pipes in a row, or a number, a string or a no-break space where the name goes | Write an ASCII name after the pipe |
| `Error::Syntax` | `Syntax` | `` `:` or `\|` is expected after a filter name `` | Text follows the filter's name: `upper extra` | Write `:` before arguments, or a `\|` before the next filter |
| `Error::Syntax` | `Syntax` | `filter arguments are expected after :` | A colon with no arguments: `trim:` | Remove the colon or add an argument |
| `Error::Syntax` | `Syntax` | `filter arguments cannot be named` | A label at the top level of the arguments: `substr:start:0` | Write the argument's value |
| `Error::MissingFilter(name)` | `Render` | the name | No built-in, custom filter or `Str` method has the name | Register it, or fix the spelling; a `Str` method's name also matches in snake_case |
| `Error::ReservedFilter(name)` | none | ``filter `name` is built in and cannot be replaced`` | `Filters::register` with the name of a built-in or `hasMacro` | Choose another name |
| `Error::Argument { filter, message }` | `Render` | ``filter `substr`: expects at least 2 arguments, 1 given`` | A built-in or a `Str` method got a value or an argument it cannot use | Pass the argument the message names |
| `Error::Conversion(message)` | `Render` | `expects a string, got array` | A custom filter read a list or a map with `php::text` or `php::integer` | Read the field you need before the filter |

A `Str` method that is no filter here is a missing filter too; the error's `help` says why, as in
`` `random` is not a filter here: it makes a random string. ``

## Common symptoms and fixes

### The render fails with `unexpected token |` in an echo

- **Cause:** The filters are not registered on the environment: `blade::register` was not called, or
  `FiltersServiceProvider` is missing from the application's providers. The engine has no pipe operator,
  so the echo is not an expression.
- **Fix:** Build the environment with `oxblade_filters::blade::register(Environment::builder(views), Arc::new(filters))`,
  or add the provider as [Laravel for Rust](laravel.md) shows.

### The render fails with ``unknown function `oxblade_filters::echo` ``

- **Cause:** A template calls the package's helpers on an environment where `blade::register` did not
  run: directly, or through a compiled template that was lowered on another environment.
- **Fix:** Register the filters on every environment that renders templates with pipes, before it
  compiles any. Leave the names `oxblade_filters::pipe` and `oxblade_filters::echo` to the package.

### A filtered echo prints something else than the custom filter returns

- **Cause:** Application code registered a helper named `oxblade_filters::pipe` or `oxblade_filters::echo`
  after the package's registration, and it replaced the package's own.
- **Fix:** Rename the application's helper.

### `a filter name is expected after |` in a template copied from a web page or a word processor

- **Cause:** A no-break space (U+00A0) stands between the pipe and the name. It is not a space here, and
  not part of a name.
- **Fix:** Replace it with a space.

### A filter works in an echo and not in `:title="…"` or in a directive's argument

- **Cause:** A bound attribute is not an echo, and directive arguments are opaque to the engine, so
  neither is transformed.
- **Fix:** For an attribute, write `title="{{ value | filter }}"`. In a directive's argument, call the
  engine's function: `@include('partial', { 'k': str::upper('a') })`.

### `date` prints `1970-01-01`

- **Cause:** The port's date reader does not read the value: a relative part such as `+1 day`, which
  needs the current time; a date outside the calendar, such as `1999-02-31`; or a format it does not
  know.
- **Fix:** Pass a date in one of the formats [the guide lists](filters.md#dates), or compute the date
  before the render. Check the value for a timezone name or a weekday, which the reader does not take.

### `expects a string, got array` from a custom filter

- **Cause:** The filter called `php::text` or `php::integer` on a list or a map, for example on a row
  where it needed one field.
- **Fix:** Read the field first: `value.field("name")`, and pass that to `php::text`.

### A `purify` echo fails

- **Unknown filter:** Enable `purifier` for standalone Blade or `laravel-purifier` for a
  container-configured policy.
- **Unknown profile:** Pass the exact name of a configured profile, or omit the argument for the
  default policy.
- **Cannot resolve Laravel's Purifier service:** Add `PurifierServiceProvider` and check its
  configuration. See [Laravel for Rust](laravel.md#html-purification).

### A custom filter cannot return a `Value` it stored

- **Cause:** The compiler rejects a filter that returns a `Value` it made before the render: `Value` is
  tied to the lifetime of the render.
- **Fix:** Build the result inside the filter, from the value it receives or from owned data such as a
  `String` or a `&'static str`.

### The error says `expects a string, got object`

- **Cause:** A closure, or another engine object, reached a filter that reads text, as in
  `{{ |x| x | upper }}`.
- **Fix:** Filter the value you want to print, not the closure.
