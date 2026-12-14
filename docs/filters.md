# Pipe filters

Pipe syntax (`{{ name | trim | ucfirst }}`), built-in filters, argument rules and custom filter registration.

## The syntax

```blade
{{ value | filter | filter:argument, argument }}
```

The value and the arguments are oxblade expressions. The filters run from left to right, and each one
receives the result of the one before it. The result of the last filter is printed and escaped, as any
echo is:

```blade
{{'a b'|slug}}
{{ '<b>hi</b>' | upper }}
```

```html
a-b
&lt;B&gt;HI&lt;/B&gt;
```

A filter name resolves to one of three things, in this order:

1. one of the seven built-ins below;
2. a custom filter registered on `Filters` with [`Filters::register`](#custom-filters), which matches its
   name exactly;
3. a `Str` method the engine provides, matched without regard to ASCII case and underscores, so `afterLast`,
   `AFTERLAST` and `after_last` all find `Str::afterLast`.

A name that resolves to nothing is a render error whose message is the name, as
`MissingBladeFilterException` is in PHP.

### Which bars are filters

The port reads the echo the way the engine does, so a bar is a filter pipe only when it follows a
complete expression outside brackets:

| You write                        | It is                                                    |
| -------------------------------- | -------------------------------------------------------- |
| `a \|\| b`                       | the logical or                                           |
| `a \|\| b \| upper`              | the logical or, then a filter                            |
| `items.filter(\|row\| row.on) \| upper` | a closure, then a filter on its result            |
| `\|\| 1 \| upper`                | a closure with no parameters, then a filter             |
| `helper(a \| b) \| upper`        | a pipe inside brackets is the engine's; then a filter   |
| `match n { 1 \| 2 => 'a', _ => 'b' } \| upper` | a pattern alternative, then a filter       |
| `'a\|b' \| trim`                 | a pipe inside a string is text                           |
| `x // note \| not a pipe`        | a pipe inside a comment is text                          |
| `1.. \| upper`                   | a range whose end is a closure; write `(1..) \| upper`  |

See [Migrating from PHP](migrating-from-php.md) for template examples.

### What is refused

These are compile errors. The engine reports them at the echo, and the message ends with the byte offset
of the mistake inside the echo:

| You write                       | The error                                        |
| ------------------------------- | ------------------------------------------------ |
| `\| upper`                      | a value is expected before `\|`                  |
| `name \|`, `name \| \| upper`   | a filter name is expected after `\|`             |
| `name \| 'upper'`, `name \| 1`  | a filter name is expected after `\|`             |
| `name \| upper extra`           | `:` or `\|` is expected after a filter name      |
| `name \| trim:`                 | filter arguments are expected after `:`          |
| `name \| substr:start:0`        | filter arguments cannot be named                 |

A filter name is an ASCII word that does not start with a digit, so a name can never carry an expression.
A labeled argument inside brackets, as in `f:helper(x:1)`, is left to the engine.

## The built-ins

They are the seven methods of PHP's `BladeFilters` class. Their names match without regard to ASCII case.

| Filter | PHP | Example | Prints |
| --- | --- | --- | --- |
| `currency` | `BladeFilters::currency($value, $currency = '$', $left = true)` | `{{ '17.99' \| currency:'CHF' }}` | `CHF 17.99` |
| | | `{{ '17.99' \| currency:'€',false }}` | `17.99 €` |
| `date` | `BladeFilters::date($value, $format = 'Y-m-d')` | `{{ '1999/12/31' \| date }}` | `1999-12-31` |
| | | `{{ '1999/12/31' \| date:'F j, Y' }}` | `December 31, 1999` |
| `trim` | PHP's `trim` | `{{ '  a  ' \| trim }}` | `a` |
| `substr` | `mb_substr` | `{{ 'My name is' \| substr:0,2 }}` | `My` |
| | | `{{ 'My name is' \| substr:-3 }}` | `is` |
| | | `{{ 'abcdef' \| substr:1,-2 }}` | `bcd` |
| `ucfirst` | `BladeFilters::ucfirst($value)` | `{{ 'john' \| ucfirst }}` | `John` |
| `lcfirst` | `BladeFilters::lcfirst($value)` | `{{ 'John' \| lcfirst }}` | `john` |
| `reverse` | `BladeFilters::reverse($value)` | `{{ 'hello' \| reverse }}` | `olleh` |

A built-in reads whatever it receives the way PHP does: `null` is an empty string, `true` is `1`, a
number is its digits, and a list is an error that names the filter. An argument of `substr` is read as an
integer: a float is truncated, a boolean is 0 or 1, and a string only counts when it is numeric as a
whole. An extra argument is ignored, as it is for a PHP function.

## `Str` methods as filters

Any `Str` method that reads its value can follow a pipe. These 83 are offered:

`after`, `afterLast`, `apa`, `ascii`, `before`, `beforeLast`, `between`, `betweenFirst`, `camel`,
`charAt`, `chopEnd`, `chopStart`, `contains`, `containsAll`, `convertCase`, `doesntContain`,
`doesntEndWith`, `doesntStartWith`, `endsWith`, `excerpt`, `finish`, `fromBase64`, `headline`, `initials`,
`inlineMarkdown`, `isAscii`, `kebab`, `length`, `limit`, `lower`, `ltrim`, `mask`, `markdown`, `numbers`,
`padBoth`, `padLeft`, `padRight`, `pascal`, `plural`, `pluralPascal`, `pluralStudly`, `position`,
`repeat`, `rtrim`, `singular`, `slug`, `snake`, `squish`, `start`, `startsWith`, `studly`, `substrCount`,
`substrReplace`, `take`, `title`, `toBase64`, `transliterate`, `ucsplit`, `ucwords`, `unwrap`, `upper`,
`wordCount`, `wordWrap`, `words`, `wrap`, `deduplicate`, `is`, `isMatch`, `match`, `matchAll`, `remove`,
`replace`, `replaceArray`, `replaceEnd`, `replaceFirst`, `replaceLast`, `replaceMatches`, `replaceStart`,
`swap`, `isJson`, `isUlid`, `isUrl`, `isUuid`.

The built-ins come first, so `trim`, `ucfirst`, `lcfirst`, `substr` and `reverse` are always the
built-ins above.

```blade
{{ text | trim | title | limit:10 }}
{{ 'one two three four' | words:3,'…' }}
{{ 'abc' | contains:'b' }}
{{ 'abc' | length }}
{{ 'apple' | plural:2, true }}
{{ '**a**' | markdown }}
```

For `text` = `   long and Badly Formatted text....way too long`, they print:

```text
Long And B...
one two three…
1
3
2 apples
&lt;p&gt;&lt;strong&gt;a&lt;/strong&gt;&lt;/p&gt;
```

### Arguments and output

- **The value is always the first argument**, as it is in PHP, whatever the method's own order is.
  `Str::is($pattern, $value)` is called as `Str::is($value, $pattern)`: `{{ 'foo*' | is:'foobar' }}`
  prints `1`, and `{{ 'foobar' | is:'foo*' }}` prints nothing, because the pattern is `foobar`. The
  same holds for `isMatch`, `match`, `matchAll`, `remove`, the `replace…` methods and `swap`.
- **A boolean prints `1` or nothing, a number its digits.** A result that is a list, as `ucsplit` and
  `matchAll` give, causes a render error.
- **`markdown` and `inlineMarkdown` return HTML as text.** The echo escapes it, as `e()` does in PHP.
- **`fromBase64` decodes to text.** Bytes that are not UTF-8 cause a render error.
- **A parameter that is typed in PHP is read as PHP reads it.** `repeat` and `take` take the count or the
  length as an integer, truncated from a float; `deduplicate`, `repeat` and `convertCase` refuse `null`
  with an error, where an untyped parameter reads it as an empty string.

The rest of `Str` is not offered, and a template that names one of these methods gets a missing filter
whose help text says why:

| Methods | Why |
| --- | --- |
| `random`, `password`, `uuid`, `orderedUuid`, `uuid7`, `ulid` | they make a value instead of reading one |
| `createRandomStrings…`, `createUlids…`, `createUuids…`, `freezeUlids`, `freezeUuids`, `flushCache` | they change global state |
| `macro`, `mixin`, `flushMacros` | a template cannot change the registry; use `Filters::register`, `Filters::extend` and `Filters::clear` |
| `of`, `parseCallback` | they return a `Stringable` or an array, which is no text for the next filter |
| `__callStatic` | it is the dispatch that finds the other methods |
| `toStringOr` | it is private |

`{{ 'exclaim' | hasMacro }}` prints `1` when a custom filter named `exclaim` is registered. Other
inputs print an empty string. Register a `Str` extension as a custom filter to make it visible to
`hasMacro`.

## Dates

`date` is `date($format, strtotime($value))`. The port reads these inputs, and the engine formats the
date in UTC:

- `1999-12-31` and `1999/12/31`;
- `31-12-1999` and `31.12.1999`, day first, and `12/31/1999`, month first, as PHP reads the slashes;
- `31 December 1999` and `December 31, 1999`, with the month's full name or its first three letters;
- a bare `19991231`;
- a time after any of them, `1999/12/31 23:59:59`, with `Z` or an offset such as `+02:00`, `+0200` or
  `+02`: the time is converted to UTC before it is formatted, as `strtotime` and `date` do.

Convert application-local times before passing them to a view that uses UTC. Unsupported formats,
relative dates such as `+1 day`, and invalid calendar dates such as `1999-02-31` give the epoch,
`1970-01-01`. Compute relative dates before rendering.

## Purifying HTML

Enable `purifier` to register `purify` on every standalone `Filters` registry, including
`Filters::new()`. The name is reserved while this feature is enabled.

```toml
oxblade-filters = { version = "0.3", features = ["purifier"] }
```

```blade
<div>{{ body | purify }}</div>
<div>{{ comment | purify:'comments' }}</div>
```

The first echo uses the default policy. The second selects a profile named `comments`, which you
must configure. To supply profiles, depend on `laravel-rust-purifier-core` 0.2.1 or later on the 0.2
line and pass a configured `Purifier` to `Filters::with_purifier`.

```rust
use laravel_rust_purifier_core::{DirectiveMap, Purifier, PurifierConfig, PurifierError};
use oxblade_filters::Filters;

fn comment_filters() -> Result<Filters, PurifierError> {
    let comments = DirectiveMap::from_iter([("HTML.Allowed".into(), "i".into())]);
    let config = PurifierConfig::default().with_profile("comments", comments);
    Ok(Filters::new().with_purifier(Purifier::new(Some(config))?))
}
```

`purify` reads its input as text using the same conversions as `php::text`. Pass either zero arguments
or one nonempty string naming a configured profile. An unknown profile, invalid argument, unsupported
input type or sanitizer error fails the render. The cleaned markup renders without double-escaping and
belongs only in an [HTML element body](security.md#html-purification). For a container-configured
policy, see [Laravel for Rust](laravel.md#html-purification).

## Custom filters

A custom filter is a function that receives the value as it is and the arguments the template passed:

```rust
use oxblade::value::Value;
use oxblade_filters::{Filters, php};

let mut filters = Filters::new();
filters.register("exclaim", |value: &Value, args: &[Value]| {
    let suffix = match args.first() {
        Some(suffix) => php::text(suffix)?,
        None => "!".to_owned(),
    };
    Ok(Value::string(format!("{}{}", php::text(value)?, suffix)))
})?;
assert_eq!(
    filters.apply("exclaim", &Value::string("hi"), &[Value::string("?")]).unwrap().display().unwrap(),
    "hi?"
);
```

In a template, `{{ 'hi' | exclaim:'?' }}` prints `hi?` and `{{ 'hi' | exclaim }}` prints `hi!`, because
the filter supplies its own default where the argument is missing.

- **Read the value as PHP would** with `php::text`, `php::truthy` and `php::integer`. They turn `null`,
  a boolean, a number or a numeric string into what a PHP function would see, and refuse a list or a map
  with `Error::Conversion`.
- **Name the filter in an error about a value** with `Error::Argument { filter, message }`. It becomes a
  render error, as `ArgumentCountError` and `TypeError` do in Laravel.
- **Build the result inside the filter.** A `Value` belongs to the lifetime of the render, so a filter
  makes its result from the value it receives or from owned data; it cannot return a `Value` it made
  elsewhere and kept.
- **Return plain text unless you mean otherwise.** `Value::string` is escaped by the echo. A custom
  filter is application code and may return `Value::html`, which the echo prints as it is; see
  [Security](security.md).

`Filters::register` replaces a filter of the same name, as `BladeFilters::macro` does, and refuses the
name of a built-in or `hasMacro` with `Error::ReservedFilter`. `Filters::extend` adds the filters of
another registry, replacing your own only when its second argument is `true`, as `mixin` does.
`Filters::contains` answers whether a name is registered, as `hasMacro` does, and `Filters::clear`
removes every custom filter, as `flushMacros` does.

### What a value keeps through a chain

A filter's result keeps its type for the next filter, as it does in PHP: a custom filter that returns a
boolean gives the next filter a boolean. Only the last result is read the way PHP echoes it: `null`
prints nothing, `true` prints `1`, `false` prints nothing, and a float prints in PHP's notation.

### Reserved names

The lowering calls two helpers, `oxblade_filters::pipe` and `oxblade_filters::echo`, which
`blade::register` adds to the environment. Their names are reserved. Application code that registers a
helper of one of these names after the package's registration replaces the package's own, as any later
registration of a helper does, so leave the two names to the package.
