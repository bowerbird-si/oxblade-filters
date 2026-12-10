# oxblade-filters: plan

A port of [`conedevelopment/blade-filters`](https://github.com/conedevelopment/blade-filters) 1.2.0 to oxblade.
The PHP package is MIT, so its code may be translated; `NOTICE` keeps its licence and every translated file
says so in a header (`STANDARDS.md` section 2). This is the plan for the first release. Decisions that outlive
it go to `design/decisions/`; the threat model is `design/threat-model.md`.

Revision 3. The first review asked for the PHP behaviour to be read from the fixtures, the Macroable API to
be inventoried, a dispatch contract and an application-backed oracle. The second asked for the pipe rule to
follow the engine's real keywords, a per-method contract for `Str`, the value kinds at both boundaries, dates
with their timezone and rollover, fixtures for every difference, and the release evidence to be part of the
plan. This revision carries all of that.

Revision 4, written after the build and the release audits. These parts of revision 3 changed while the
port was built against oxblade 0.5.2; the rest is what shipped.

- Section 1: an instance call, `(new BladeFilters)->slug('a b')`, resolves like `__callStatic` in PHP, as
  the oracle shows, so `Filters::apply` covers it. `BladeFilters::hasMacro` does not see a `Str` macro in
  PHP; here a `Str` macro is a custom filter, which `hasMacro` sees.
- Section 2: the crate depends on `oxblade` 0.5.2, where `echo_source` shipped.
- Section 3: `{{ | upper }}` is refused with "a value is expected before `|`". A chain that starts with
  its pipe reads as a closure's parameters and is left to the engine. `??` is one operator that expects
  an expression, so the closure after it in `{{ 'kept' ?? |x|x }}` is not split into filters. A line
  comment may end a filter, as it may end the value, and a colon followed only by blanks, a comment or a
  line break is refused. A non-ASCII character that starts no word is one token: fuzzing found that the
  parser stopped on it. The lowering writes the source once, so it takes time linear in the number of
  filters; an earlier draft copied the whole lowered source once per filter. Every syntax error's text
  ends with its byte offset in the echo.
- Section 4: the value is the first argument of every `Str` call, whatever the method's own order, as a
  PHP template passes it. So `Read::AsIs` passes the value first, and `{{ 'foobar' | is:'foo*' }}` is
  false, as in PHP. A parameter that PHP types `string` refuses `null`; one typed `int` takes a float
  truncated, a boolean and a numeric string. A test reads these from the oracle's list of parameters.
  `deduplicate` takes a `string`, so it reads its value as text. An integer string of digits only is read
  exactly, and the whitespace allowed around a number is PHP's, which does not include a no-break space.
  `date` also reads a time after a date with a month's name, and a year written with more than two
  digits is itself, so `0099-01-01` stays `0099-01-01`. The audits found that an offset which begins with
  a multibyte character unwound the render; the reader takes its sign as one ASCII byte now, and a fuzz
  target covers it. `fromBase64` of bytes that are not UTF-8 is an error, where PHP passes the bytes on.
- Section 5: `Filters::apply` returns the engine's error. The error for a `Str` method the port refuses
  carries the reason as help text.
- Section 6: 81 cases differ from PHP. `conformance/fixtures/differences.json` holds each one with the
  port's output. The matrix has two rows more than planned, `str.refused` and `provider.discovery`, and
  two planned as covered are `diverged`: `str.macro`, because `hasMacro` sees a `Str` macro here, and
  `compiler.order`, because the engine hands the transform other text than PHP's extension runs on.
- Section 7: `filter.date-relative` stays `planned`, so the level is `core`.
- Section 8: the fixtures come from five groups and 546 cases. The `str` group calls each `Str` method
  through a filter name, the way a template does. The `compile` group is compared by the number of
  filter calls the transform makes, which the tests read from the echoes the engine hands over. There
  are two fuzz targets, for the pipe parser and for the date reader. The pipe target compares the
  characters of the lowered source with those of the input without punctuation and blanks, and skips
  that check on a source with a comment marker; `the_lowering_is_exact_on_generated_chains` compares
  every byte on a grid of values, filters and arguments.

## 1. What the PHP package does

Three classes and an exception, with no configuration, routes, commands or views.

**The compiler extension.** `BladeFiltersServiceProvider::boot` adds `BladeFiltersCompiler::compile` with
`Blade::extend` semantics. Blade runs extensions on each inline-HTML token after it has stored `@verbatim`
and `@php` blocks, removed comments and compiled component tags, and before it compiles echoes and
statements. So the extension sees every `{{ … }}` that is left, including legacy triple-brace echoes and
echoes inside directive arguments, and never a component tag attribute.

`compile` then uses four regular expressions:

1. The outer one finds `{{ … }}` up to the first literal `}}` whose braces are not preceded by `@`. Without
   the `s` flag it never matches an echo that spans lines, and a `}}` inside a string ends the echo.
2. The first pipe is the earliest `|` followed only by balanced quotes or backticks and no unquoted `)`.
   Quotes are counted without regard for escapes or for one quote inside another. That is what makes
   `('a' | 'b') | upper` work, `substr:0, (1 + 1)` fail, and `'a|b\'c' | trim` mis-parse.
3. The chain is split at each such pipe and `array_filter` drops the empty pieces and the piece `"0"`, which
   is why `| |`, `||` and `| 0` pass.
4. Each filter is split at each colon that leaves balanced quotes, and only the first two pieces are kept.
   `substr:0:2` therefore calls `substr($value, 0)` and drops the `2`.

The value is then rebuilt with `str_replace`, which removes the chain's text from the echo wherever it
occurs, including inside the value (`"| upper " . $name | upper` loses `"| upper "` from its value).

**Resolving a name.** `BladeFilters` uses Laravel's `Macroable` trait and answers static calls:

1. its real static methods: the seven built-ins, and the trait's `macro`, `mixin`, `hasMacro` and
   `flushMacros`, which PHP resolves before `__callStatic`;
2. a macro of that name, exactly;
3. any `Str` method, without regard to letter case;
4. a `Str` macro;
5. otherwise `MissingBladeFilterException`, whose message is the name.

So a template can write `{{ 'upper' | hasMacro }}` and print nothing, and `{{ 'x' | flushMacros }}` empties
the registry while the page renders.

**The public API.**

| Member | Behaviour |
| --- | --- |
| `currency($value, $currency = '$', $left = true)` | `"$currency $value"`, or the other way round when `$left` is false in PHP's terms |
| `date($value, $format = 'Y-m-d')` | `date($format, strtotime($value))`; an unparseable value gives the epoch |
| `trim($value)` | PHP's `trim` |
| `substr($value, $start, $length = null)` | `mb_substr`; a null length runs to the end |
| `ucfirst($value)`, `lcfirst($value)` | the first code point in upper or lower case, with full case mapping |
| `reverse($value)` | `strrev`, which reverses bytes |
| `macro($name, $macro)` | adds a macro, replacing one of the same name |
| `mixin($mixin, $replace = true)` | adds each public and protected method of `$mixin` as a macro; with `$replace` false it keeps the macros it already has |
| `hasMacro($name)` | whether a macro exists |
| `flushMacros()` | removes every macro |
| `__callStatic($method, $parameters)` | the resolution above |
| `__baseCallStatic($method, $parameters)` | a macro only, otherwise `BadMethodCallException` |
| `__call($method, $parameters)` | the trait's instance dispatch, reachable only by instantiating the class |
| `BladeFiltersCompiler::compile($value)` | the template transform |
| `BladeFiltersServiceProvider`, `extra.laravel.providers` | registration and package discovery |
| `MissingBladeFilterException` | thrown for an unknown filter |

## 2. Where it plugs into oxblade

oxblade's expression language has no pipe operator, and nothing can rewrite the source of one echo:
[oxblade#55](https://github.com/bowerbird-si/oxblade/issues/55) adds
`EnvironmentBuilder::echo_source(registration, transform)` for it. The transform receives the source of each
escaped echo, in template text and in component attribute values, before the expression is parsed, with
Blade comments removed. It returns `None` to keep the source, `Some(text)` to parse `text` in its place, or an
error that fails the compilation at the echo. The change is
[oxblade#111](https://github.com/bowerbird-si/oxblade/pull/111), reviewed for oxblade 0.3.5. A bound
attribute, `:title="…"`, is not an echo, so the transform does not see it.

This crate needs that release. Until it is on crates.io, development builds against the branch through a
local patch that is never committed, and the first release waits for it.

The transform calls two helpers, `oxblade_filters::pipe` and `oxblade_filters::echo`, which the crate
registers on the environment. The names are documented as reserved and are not isolated: application code
that registers a helper of the same name replaces them, a template's `@use` can alias the first segment of
the path, and a view binding of that name can shadow the path. Templates, application code and the
environment's registrations are trusted, as in the engine's threat model; the README states all three facts.

## 3. The pipe syntax

An escaped echo may carry a chain after its value:

    {{ value | filter | filter:argument, argument }}

The value and the arguments are ordinary expressions and are copied as written. Three things are parsed
here: where the chain starts, each filter name, and where its arguments begin.

**Finding pipes.** The echo source is tokenized once: strings (`'…'` and `"…"` with backslash escapes),
comments (`//` to the end of the line, `/* */`), brackets, identifiers, raw identifiers and numbers, and
single characters otherwise. A `|` is a filter pipe only when it follows a complete expression at bracket
depth zero. The rule follows the engine's grammar (`syntax.rs` in oxblade), whose only keywords in an
expression are `as`, `else`, `if`, `in` and `match`:

| Source                     | Read as                                               |
| -------------------------- | ----------------------------------------------------- |
| `a \|\| b`                 | one token, the logical or                             |
| `\|\| expr` where an expression is expected | a closure with no parameters              |
| `\|x, y\| expr`            | a closure; its parameters run to the next `\|`         |
| `\| \| expr`               | a closure with no parameters, spaced                  |
| `1..\|x\| x`               | a range whose end is a closure                        |
| `\|x\| x \| f`             | a closure, then a filter                              |
| `match v { A \| B => .. }` | a pattern alternative, inside brackets                |
| `'a\|b'`, `"a\|b"`, `/* a\|b */` | content                                           |
| `r#if \| f`                | a raw identifier, then a filter                       |
| `a? \| f`, `a ?? b \| f`, `php::upper(a) \| f` | a complete expression, then a filter   |
| `return \| upper`          | `return` is an identifier in the engine: a filter on a binding |
| `1.. \| upper`             | a range whose end is a closure; write `(1..) \| upper` |
| `x // note \| not a pipe`  | a comment to the end of the line; its newline stays in the value |

Source the engine would reject on its own is left to the engine, so its diagnostics keep their positions:
an unterminated string or comment, a bracket that is never closed, or a `|` inside brackets after an
expression.

**Reading the chain.** Each segment after a pipe is a name and optional arguments. Spaces, tabs and comments
may follow the name. Errors, reported at the echo:

| Source                        | Error                                              |
| ----------------------------- | -------------------------------------------------- |
| `{{ \| upper }}`              | a value is expected before `\|`                    |
| `{{ name \| }}`, `{{ name \| \| upper }}` | a filter name is expected after `\|`   |
| `{{ name \| 'upper' }}`, `{{ name \| 1 }}` | a filter name is expected after `\|`   |
| `{{ name \| upper extra }}`   | `:` or `\|` is expected after a filter name        |
| `{{ name \| trim: }}`         | filter arguments are expected after `:`            |
| `{{ name \| substr:start:0 }}` | filter arguments cannot be named, at the top level only |

The engine evaluates a labeled argument and drops its label, which would hide a mistake PHP rejects; the
parser rejects a label that is a filter's own argument, and leaves a label inside brackets, as in
`f:helper(x:1)`, to the engine.

**Rewriting.** `V | f | g:a,b` becomes nested calls, innermost filter first, and the outermost call is the
`echo` helper:

    oxblade_filters::echo(oxblade_filters::pipe((V), "f"), "g", a, b)

The value is parenthesized, so it is always one argument, and copied as written; only spaces and tabs are
trimmed around it, so a value ending in a line comment keeps the newline that ends the comment. The arguments
are copied as written and parsed by the engine, which reports their errors inside the echo. A filter name is
emitted as a string literal. The lowering makes one pass and writes a constant amount per filter, so its
output is linear in the length of the source; the engine caps a transformed echo at 8 MiB and its nesting at
96 levels.

## 4. The dispatch contract

`pipe(value, name, arguments…)` runs one filter and returns its result as it is. `echo(value, name,
arguments…)` runs the last filter of a chain and converts its result the way PHP echoes it. Through a chain a
value keeps its type, as in PHP, where a filter that returns a boolean hands a boolean to the next one.

**Value kinds.** The engine's `Value` kinds, at the boundary where each matters:

| Kind                 | Inside the chain, as a filter's value                                            | At the echo                      |
| -------------------- | -------------------------------------------------------------------------------- | -------------------------------- |
| `Null`               | an empty string where text is expected                                           | an empty string                  |
| `Bool`               | `1` or an empty string where text is expected; itself for a truth test           | `1` or an empty string           |
| `Int`                | itself; its digits where text is expected                                        | itself                           |
| `Float`              | itself; its PHP string form, precision 14, where text is expected                | its PHP string form              |
| `Str`                | itself                                                                            | itself, escaped                  |
| `Html` (trusted)     | its text, as a plain string: PHP would read it through `__toString`              | escaped like a string            |
| `Json` (borrowed)    | its scalar form by these rules                                                    | by the scalar rules              |
| `List`, `Map`        | an error where text is expected; itself where the PHP method takes an array      | an error, as PHP's warning does  |
| `Object` (date, …)   | an error where text is expected; truthy for a truth test                         | an error                         |

The error is `Error::Argument` naming the filter.

**Resolving a name** follows PHP, with the engine's `str::` functions in place of `Str`:

1. The seven built-ins. Their names match without regard to ASCII case.
2. `hasMacro` (as `Filters::contains`), because PHP answers it as a filter. `macro`, `mixin` and
   `flushMacros` are not filters: a template cannot change the registry here (section 6).
3. Custom filters registered on `Filters`. Names match exactly.
4. A `Str` method from an explicit table, `STR_FILTERS`, with one row per method: the PHP name, the engine's
   `str::` function or none, and how the value is read, `Text` (converted to a string as in the table above)
   or `AsIs`. `AsIs` is for the methods that PHP guards with `is_string` (`isJson`, `isUlid`, `isUrl`,
   `isUuid`, `deduplicate`) and for those whose first parameter is not the subject (`is`, `isMatch`, `match`,
   `matchAll`, `remove`, `replace`, `replaceArray`, `replaceEnd`, `replaceFirst`, `replaceLast`,
   `replaceMatches`, `replaceStart`, `swap`). `123 | isJson` is therefore false, as in PHP. A name matches a
   row without regard to ASCII case and underscores, so `afterLast`, `AFTERLAST` and `after_last` all
   resolve. The oracle lists `Str`'s static methods and parameters at the pinned release; a test checks
   that every one of them is in the table, offered or refused with a reason.
5. Otherwise `Error::MissingFilter(name)`, a render error whose message is the name, like
   `MissingBladeFilterException`.

**Arguments.** Arguments are evaluated by the engine and converted as each filter needs:

- `substr` bounds follow PHP 8 in a Laravel application: an integer as it is, a float truncated, a boolean as
  0 or 1, `null` as 0, and a string only when it is numeric as a whole, surrounding whitespace allowed. A
  string that merely starts with digits is a warning in PHP, so an exception in Laravel, and an error here.
  A value beyond a 64-bit integer is an error too. A null length runs to the end.
- `currency`'s third argument is false for `false`, `0`, `0.0`, an empty string, the string `"0"`, an empty
  list or map, and `null` (the engine's `php::boolval`); its symbol follows the string conversion.
- `date`'s format follows the string conversion.
- `Str::plural`'s count is an integer, or the length of a list or map, as PHP counts a countable; its third
  argument, truthy, prefixes the count through the engine's `str::plural_with_count`.
- The other `Str` arguments are passed as they are; the engine's function checks them.

A missing argument is `Error::Argument`, as `ArgumentCountError` is; an extra one is ignored, as a PHP user
function ignores it.

**Dates.** `date` formats a parsed date with the engine's PHP `date` formats. The engine's parser accepts ISO
dates and date-times only, where `strtotime` accepts more, so a small normalizer runs first and hands it an
ISO string: `1999/12/31` and `1999-12-31`, `31 December 1999` and `December 31, 1999` with full or
three-letter month names, `12/31/1999` (month first, as PHP reads slashes), `31-12-1999` and `31.12.1999`
(day first, as PHP reads dashes and dots), a time after any of them, `1999-12-31 23:59:59`, and a bare
`19991231`. A date with an offset, `1999-12-31T23:59:59+02:00`, is converted to UTC before it is formatted,
as `strtotime` and `date` do. A date that does not exist in the calendar, `1999-02-31`, is normalized by
`strtotime`; here it gives the epoch. Everything outside these formats gives the epoch as well, whether or
not `strtotime` would have parsed it: relative dates included, which need the current time that a helper
cannot read. The row for `strtotime`'s remaining grammar stays `planned` until a parser covers it. The
timezone is the engine's, UTC by default.

**Work limits.** The built-ins do work linear in their input. The `str::` functions run through the engine's
formatting dispatch with the engine's default call limits (8 MiB of output, 100 000 expansions, depth 64),
not with the render's budget, because a helper has no access to that budget. The threat model says so.

## 5. Public API

```rust
// Always available.
pub mod pipe {
    pub fn rewrite(source: &str) -> Result<Option<String>, Error>;
}
#[non_exhaustive]
pub enum Error { MissingFilter(String), ReservedFilter(String), Syntax { message: String, offset: usize }, Argument { filter: String, message: String } }
pub type Result<T, E = Error> = std::result::Result<T, E>;

// Behind the default feature "blade", with the engine.
pub mod filters { /* the seven built-ins on Values, each with a doc comment naming its PHP method */ }
pub struct Filters { /* … */ }
impl Filters {
    pub fn new() -> Self;                                   // also Default and Clone
    pub fn register<F>(&mut self, name: impl Into<String>, filter: F) -> Result<(), Error>
    where F: for<'a, 'v> Fn(&'a Value<'v>, &'a [Value<'v>]) -> Result<Value<'v>> + Send + Sync + 'static;
    pub fn extend(&mut self, other: &Filters, replace: bool);   // PHP: mixin
    pub fn clear(&mut self);                                // PHP: flushMacros
    pub fn contains(&self, name: &str) -> bool;              // PHP: hasMacro
    pub fn apply<'v>(&self, name: &str, value: &'v Value<'_>, args: &'v [Value<'_>]) -> Result<Value<'v>>;
}
impl From<Error> for oxblade::Error;   // MissingFilter and Argument are render errors, Syntax a syntax error

pub mod blade {
    /// Registers the transform and the two helpers, `oxblade_filters::pipe` and `oxblade_filters::echo`.
    pub fn register<L: Loader>(builder: EnvironmentBuilder<L>, filters: Arc<Filters>) -> EnvironmentBuilder<L>;
}

// Behind the feature "laravel".
pub struct FiltersServiceProvider { /* … */ }   // .filter("shout", |value, args| …)
```

- A custom filter receives the value as it is. One that returns a boolean, null or a float is converted by
  `echo`, not by `pipe`.
- `register` replaces a filter of the same name, as `macro` does, and returns `Error::ReservedFilter` for a
  built-in's name. PHP ignores such a macro silently, because its built-in wins; templates render the same.
- The helper names and the transform's registration (`oxblade-filters`, version `1`) are private. The
  registration's version is bumped when the lowering changes.
- Dependencies: `oxblade` and `oxblade-laravel` at the first release that carries `echo_source` (0.3.5 if it
  ships there), `laravel-rust` 0.2 without default features. CI builds the crate with no default features,
  with `blade` and with `laravel`.

## 6. Deliberate differences from PHP

`conformance/fixtures/` holds PHP's real output for every case, and `conformance/fixtures/differences.json`
lists each case where the port differs, with the port's output and the reason. The conformance tests check
the port against that output and check that PHP's recorded output is still what the entry says. Every row
below names at least one case.

| Difference                                         | PHP                                                     | Here                                        |
| -------------------------------------------------- | ------------------------------------------------------- | ------------------------------------------- |
| An echo spanning lines (`syntax-newlines`)         | never filtered, then an undefined constant              | filtered                                    |
| Parentheses in the arguments                       | not a filter, then a parse error                        | filtered                                    |
| Unquoted colons in the arguments                   | the arguments are cut at the second colon               | a syntax error, from the engine             |
| A labeled argument                                 | an undefined constant                                   | a compile error                             |
| `filter:` with no arguments                        | accepted, as a trailing comma is in PHP                 | a compile error                             |
| Pipes in strings with escaped quotes               | parsed as filters, then a parse error                   | part of the string                          |
| A value that repeats its chain's text              | the text is deleted from the value                      | kept                                        |
| `\|\|`                                             | parsed as a filter chain                                | the logical or                              |
| `\| \|` and `\| 0`                                  | the empty or zero filter is dropped                     | a compile error                             |
| A variable as the filter name                      | calls a method named by the variable                    | a compile error                             |
| A leading or trailing pipe, a number as a name     | a parse error at render time                            | a compile error                             |
| A parenthesized bitwise or                         | supported                                               | not in the Rust dialect; an engine error    |
| Closures in the value or arguments                 | a parse error                                           | Rust syntax, supported                      |
| A filter in a component tag attribute              | never applied: `Error: Undefined constant`               | applied                                     |
| A filter in a bound attribute, `:title="a \| f"`   | never applied: `Error: Undefined constant`               | not an echo; an engine syntax error         |
| An echo inside directive arguments                 | compiled into the argument, then a parse error          | left alone: directive arguments are opaque  |
| A legacy triple-brace echo                         | corrupted, then a parse error                           | left alone; an engine syntax error         |
| An unclosed echo                                   | printed as it is                                        | an engine error                             |
| `'}}' \| upper }}`                                 | the echo ends inside the string, then a parse error     | the string is one token; filtered           |
| A raw echo of a string literal                     | printed as is                                           | the engine requires trusted HTML            |
| `reverse` on multibyte text                        | reverses bytes; the echo shows replacement characters   | reverses code points                        |
| A date the normalizer does not read                | parsed when `strtotime` reads it                        | the epoch                                   |
| A date outside the calendar                        | normalized by `strtotime`                               | the epoch                                   |
| A filter that returns an array                     | a warning, which Laravel turns into an exception        | an error at the echo                        |
| `Str` methods the engine does not provide          | run                                                    | `MissingFilter`                             |
| `Str::macro` filters                               | available                                               | registered on `Filters` instead             |
| `macro`, `mixin`, `flushMacros` as filters         | callable from a template                                | `MissingFilter`: templates cannot change the registry |
| A macro named like a built-in                      | ignored silently                                        | `Error::ReservedFilter`                     |
| `__baseCallStatic`, `__call`                       | a macro without the fallback; instance dispatch         | no equivalent: `apply` always resolves      |
| Snake_case `Str` names                             | unknown filter                                          | accepted next to the PHP names              |

## 7. Coverage matrix

`parity.toml` has one row per ability in section 1, plus the rows a reviewer needs to audit the parts that
are only partly met: the pipe syntax, name resolution, the seven built-ins and their conversions, dates (the
normalizer, the calendar and `strtotime`'s remaining grammar), the `Str` methods the README lists, the rest
of `Str` in one row and the methods not offered in another, the Macroable API (registration, its reserved
error, parameters, duplicate replacement, `hasMacro`, `mixin` with and without replacement, `flushMacros`,
and the two magic calls), the compiler extension, the provider (its boot and its discovery), the exception,
and the result of a filtered echo. Each row names the test function and the fixture cases that prove it
once it is `covered`; a `planned` row is not claimed by the release.

## 8. Proof

- **Fixtures.** `conformance/php` is a Laravel 12.75 application in miniature with the package installed;
  it is the newest Laravel line the package declares support for, and Blade's echo and extension code is
  unchanged in 13. Composer's package discovery registers the provider, and the generator fails if it was
  not discovered. Each template case is written to a view file and rendered through the view factory, so
  Blade's whitespace rules and Laravel's error handler take part. Every case that errors names the error it
  expects and, where the message is stable, a part of the message; anything else fails the regeneration.
  The clock is frozen, no case depends on the real one, and the fixtures are generated in the image pinned
  by digest in `parity.toml`. Echo fixtures hold the HTML or the error, not the compiled PHP; only the
  `compile` group holds the transformed template, because the transform is the behaviour it proves. A
  design vector lists `Str`'s static methods and parameters.
- **Conformance tests** render the `rust` templates through an environment with the filters registered.
  A case matches when the HTML is the same, or when both fail the same way: PHP's `MissingBladeFilterException`
  is the port's `Error::MissingFilter` as a render error with the same message, and a PHP parse error or
  undefined constant is a compile error or a render error of the phase `differences.json` names. Anything
  else is in `differences.json`.
- **Direct calls.** The `filters` and `resolve` fixtures are replayed against the built-ins and
  `Filters::apply`, error classes against error variants.
- **Unit tests** cover every row of the tables in section 3, the value kinds and conversions of section 4,
  the `Str` table against the oracle's list, and each Macroable member.
- **Fuzzing.** The pipe parser is fuzzed from a corpus of the fixture templates and the sources in section 3,
  with three invariants: a source without a pipe is returned unchanged, the output contains every filter
  name as a string literal and nothing else that is not a copy of the input or a helper name, and the
  parser never panics. Its output is bounded by a constant factor of its input.
- **Laravel.** An integration test boots a provider that registers a filter and renders a view through the
  application's engine.
- **Release.** `scripts/kit ci` with the quick start compiling and running, core parity at least, every
  `diverged` row documented in the README, and the two independent reviews recorded in the release pull
  request.

## 9. Security

`security_sensitive = true`: the transform parses template source into expressions. `design/threat-model.md`
is written, and it follows the engine's model: templates are code and data is untrusted. The guarantees are
that a filter returns plain text unless a custom filter says otherwise, that data never reaches the
rewritten source, that a filter name is emitted only as a string literal, that the lowering is linear and
bounded, and that the `str::` functions keep the engine's default call limits. The fuzz corpus is committed.
Both independent release reviews are named in the release pull request.

## 10. Order of work

1. The threat model.
2. The pipe parser and its unit tests.
3. The registry, the conversions, the seven built-ins and the `Str` table, against the fixtures.
4. The transform behind the oxblade branch, then the conformance tests and `differences.json`.
5. The Laravel provider and its test; the quick start.
6. README and docs.
7. `scripts/kit ci`, the release audits, and the release once oxblade ships `echo_source`.

## 11. The reviews' questions

1. **Identity.** The transform uses a private, versioned registration, bumped when the lowering changes.
2. **The helper.** A documented reserved name, not an isolated one: helpers can be overwritten, the path can
   be aliased, and a binding can shadow it. The README says so.
3. **`ReservedFilter`.** Kept: templates render as in PHP, and the error names the mistake.
4. **Booleans.** Kept typed through the chain, as PHP does. The last filter's result is converted by the
   `echo` helper, so a filtered echo prints `1` or nothing.
5. **The differences.** Each names its evidence. Two are gaps that stay `planned` rows until met:
   `strtotime`'s remaining grammar, and `Str` methods the engine does not provide.
