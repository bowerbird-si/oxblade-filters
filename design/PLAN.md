# oxblade-filters: plan

A port of [`conedevelopment/blade-filters`](https://github.com/conedevelopment/blade-filters) 1.2.0 to oxblade.
The PHP package is MIT, so its code may be translated; `NOTICE` keeps its licence. This is the plan for the
first release. Decisions that outlive it go to `design/decisions/`.

## 1. What the PHP package does

Four small classes, no configuration, routes, commands or views:

- `BladeFiltersServiceProvider` registers a compiler extension with `Blade::extend` semantics.
- `BladeFiltersCompiler::compile` finds every regular `{{ … }}` and rewrites a pipe chain into nested calls:
  `{{ $name | trim | substr:0,2 }}` becomes `BladeFilters::substr(BladeFilters::trim($name), 0, 2)`. Two regular
  expressions decide where the pipes are: one finds the chain's first pipe, the other splits it.
- `BladeFilters::__callStatic` resolves a filter name: the package's own static methods first, then a macro,
  then any `Str` method (PHP method names are case-insensitive), then a `Str` macro, and otherwise throws
  `MissingBladeFilterException` with the name as the message.
- Seven built-in filters: `currency`, `date`, `trim`, `substr`, `ucfirst`, `lcfirst`, `reverse`.

The compiler extension runs on template text after Blade has stored verbatim and PHP blocks, removed comments
and compiled component tags. So filters apply to regular echoes only, and never inside component tag
attributes, directive arguments that Blade compiled first, raw echoes, legacy echoes or `@{{ … }}`.

## 2. Where it plugs into oxblade

oxblade's expression language has no pipe operator, and until now nothing could rewrite the source of one
echo: a precompiler sees the whole template as text and would need a second copy of the lexer to find echoes
the way the engine does. [oxblade#55](https://github.com/bowerbird-si/oxblade/issues/55) adds
`EnvironmentBuilder::echo_source(registration, transform)`, a transform that receives the source of each
escaped echo, in template text and in component attribute values, before it is parsed. It returns `None` to
keep the source, `Some(text)` to parse `text` in its place, or an error that fails the compilation at the echo.
The branch is prepared for the oxblade owner's review; it targets 0.3.4 or 0.3.5.

This crate needs that release. Until it is on crates.io, development builds against the branch through a
local `[patch]` that is never committed, and the first release waits for it.

## 3. The pipe syntax

An escaped echo may carry a chain after its value:

    {{ value | filter | filter:argument, argument }}

The value and the arguments are ordinary expressions and are copied verbatim. Only three things are parsed
here: where the chain starts, each filter name, and where its arguments begin.

**Finding pipes.** The echo source is tokenized once: strings (`'…'` and `"…"` with backslash escapes),
comments (`//`, `/* */`), brackets, and everything else. A single `|` is a filter pipe when, at bracket depth
zero, it follows a complete expression. That rule keeps every other `|` alone:

- `||` is one token, the logical or, and is never a pipe.
- A `|` where an expression is expected starts a closure's parameter list; the list is skipped up to its
  closing `|`. `||` in that position is an empty parameter list.
- `|` inside strings, comments, brackets or `match` patterns is never at depth zero in expression position.

The PHP package gets cases in this list wrong; section 6 records each one.

**Reading the chain.** Each segment after a pipe is a name and optional arguments: an identifier, then either
the end, the next pipe, or `:` followed by the argument expressions. Errors, reported at the echo:

| Source                     | Error                            |
| -------------------------- | -------------------------------- |
| `{{ \| upper }}`           | a value is expected before a pipe |
| `{{ name \| }}`            | a filter name is expected after a pipe |
| `{{ name \| \| upper }}`   | a filter name is expected after a pipe |
| `{{ name \| 'upper' }}`    | a filter name is expected after a pipe |
| `{{ name \| upper extra }}` | `:` or a pipe is expected after a filter name |
| `{{ name \| trim: }}`      | filter arguments are expected after `:` |

**Rewriting.** `V | f | g:a,b` becomes nested calls, innermost first:

    oxblade_filters::pipe(oxblade_filters::pipe(V, "f"), "g", a, b)

A filter name is emitted as a string literal, so it is never parsed as a path. The value and the arguments
are not touched, so the engine parses them with its own grammar and reports their errors inside the echo.
The helper name is fixed; the application cannot choose it, and it is documented as reserved.

## 4. Runtime

`oxblade_filters::pipe(value, name, arguments…)` is a helper registered with the environment. It runs the
filter and returns its value. The echo escapes that value exactly as it escapes any expression.

**Resolution** follows PHP, with the engine's `str::` functions in place of `Str`:

1. The seven built-in filters. Their names match ASCII case-insensitively, as PHP method names do.
2. Custom filters registered on `Filters`. Names match exactly, as PHP macros do.
3. An engine function `str::<name>`: the lower-cased name, then its snake_case form when the name is
   camelCase (`afterLast` is `str::after_last`). Matching is case-insensitive.
4. Otherwise `Error::MissingFilter(name)`, a render error whose message is the name, like
   `MissingBladeFilterException`.

**Values and arguments.** PHP's built-ins take strings but PHP converts whatever arrives. The crate uses the
engine's PHP conversion helpers (`php::strval`, `php::boolval`) for the same results: an integer or float
becomes its PHP string form, `null` is an empty string, a list or map is an error, as Laravel turns PHP's
warning into an exception. `substr` converts its bounds to integers as PHP 8 does, rejecting a non-numeric
string. Extra arguments are ignored and a missing one is an error, as for a PHP user function.

**The built-ins** keep PHP's behaviour:

| Filter     | Behaviour                                                                  |
| ---------- | -------------------------------------------------------------------------- |
| `currency` | `"$currency $value"`, or `"$value $currency"` when the third argument is false in PHP's terms |
| `date`     | `date($format, strtotime($value))` with `Y-m-d` as the format; an unparseable value gives the epoch |
| `trim`     | PHP's `trim`: space, tab, newline, carriage return, NUL and vertical tab   |
| `substr`   | `mb_substr`: code-point offsets and lengths, negatives counted from the end |
| `ucfirst`  | the first code point upper-cased with full case mapping (`ß` becomes `SS`) |
| `lcfirst`  | the first code point lower-cased                                            |
| `reverse`  | see the difference in section 6                                             |

## 5. Public API

```rust
// The registry. Built-ins are always present; `register` adds what PHP calls a macro.
pub struct Filters { /* … */ }
impl Filters {
    pub fn new() -> Self;
    pub fn register(&mut self, name: impl Into<String>, filter: impl Filter) -> Result<(), Error>;
    pub fn contains(&self, name: &str) -> bool;        // custom filters only, as `BladeFilters::hasMacro`
    pub fn apply(&self, name: &str, value: &Value<'_>, args: &[Value<'_>]) -> Result<Value<'_>, Error>;
}
pub type Filter = Arc<dyn for<'a> Fn(&'a Value<'a>, &'a [Value<'a>]) -> Result<Value<'a>> + Send + Sync>;

#[non_exhaustive]
pub enum Error { MissingFilter(String), ReservedFilter(String), InvalidFilterName(String), Syntax { message: String, offset: usize }, /* … */ }

// The built-in functions, callable without an engine.
pub mod filters { pub fn currency(value: &str, currency: &str, left: bool) -> String; /* … */ }

// The echo transform and its registration (feature "blade", default).
pub mod blade {
    pub const REGISTRATION: Registration;                       // ("oxblade-filters", "1")
    pub fn rewrite(source: &str) -> Result<Option<String>, oxblade::Error>;
    pub fn register<L: Loader>(builder: EnvironmentBuilder<L>, filters: Arc<Filters>) -> EnvironmentBuilder<L>;
}

// Laravel for Rust (feature "laravel"): a service provider that registers the transform and the filters.
pub struct FiltersServiceProvider { /* … */ }   // .filter("shout", |value, args| …)
```

`register` returns `Error::ReservedFilter` for a built-in's name. PHP silently ignores such a macro, because
its built-in wins; the template behaviour is the same, and the error names the mistake.

One crate, as the brief says. The pipe parser and the filters need no engine; only `blade` and `laravel`
depend on oxblade and on `oxblade-laravel`.

## 6. Deliberate differences from PHP

The fixtures in `conformance/fixtures/` hold PHP's real output for every case. Where the port differs, the
Rust test checks the port's output and the fixture proves PHP's. Each one is a `diverged` row in
`parity.toml` and a line in the README.

| Difference                                                    | PHP                                                        | Here                                |
| ------------------------------------------------------------- | ---------------------------------------------------------- | ----------------------------------- |
| An echo spanning lines                                        | never filtered: the outer regex has no `s` flag             | filtered                             |
| Parentheses in filter arguments                               | not a filter: `)` after the pipe stops the lookahead        | filtered                             |
| Pipes inside strings with escaped quotes                      | parsed as filters, a syntax error                          | part of the string                   |
| `\|\|`, logical or                                            | parsed as a filter chain                                   | logical or                           |
| `\| \|`, an empty filter                                      | dropped silently                                           | a compile error                      |
| `\| $variable` as a filter name                               | calls a method named by the variable                       | a compile error                      |
| Parenthesized bitwise or, `('a' \| 'b') \| upper`            | supported                                                  | not in the Rust dialect; an engine error |
| Filters in component tag attributes                           | never applied: Blade compiles the tags first                | applied                              |
| Echoes inside directive arguments                             | compiled into the argument's string                         | left alone: the engine keeps arguments opaque |
| `reverse` on multibyte text                                   | reverses bytes; the echo shows replacement characters       | reverses code points                 |
| A filter that returns a boolean                               | echoes `1` or nothing                                      | echoes `true` or `false`, as the engine prints booleans |
| Snake_case `Str` names (`after_last`)                         | unknown filter                                             | accepted, along with `afterLast`     |
| `Str::macro` filters                                          | available                                                  | register them on `Filters` instead   |
| A macro named like a built-in                                 | ignored silently                                           | `Error::ReservedFilter`              |
| `'}}' | upper }}`                                             | the echo ends inside the string                            | the string is one token; filtered    |
| A raw echo of a string literal, `{!! '<b>' !!}`               | printed as is                                              | the engine requires trusted HTML     |

The last two come from the engine, not from the filters; they are listed because the fixtures show them.

## 7. Coverage matrix

About 45 rows in `parity.toml`; each names the test function and the fixture cases that prove it.

| Group      | Rows                                                                                                                                                                          |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Syntax     | pipe, chain, arguments, value forms, spacing, attribute values, escaped echo, comments/verbatim/code (core); multiline, parenthesized arguments, strings with pipes, escaped quotes, `||`, empty filter, bitwise or, variable name, raw and legacy echoes, directive arguments, component attributes |
| Resolution | built-in first, macro before `Str`, case-insensitive `Str`, case-sensitive macros, `Str` macros (diverged), missing filter (core)                                                            |
| Built-ins  | `currency`, `date`, `trim`, `substr`, `ucfirst`, `lcfirst` (core), `reverse` (core, multibyte diverged)                                                                        |
| `Str`      | the thirteen methods the README lists (core: `slug`, `limit`, `title`), and one row for the rest, provided by the engine's `str::` functions                                                  |
| Custom     | `register`, arguments with defaults, the service provider (core)                                                                                                             |
| Results    | escaping (core), non-string results (boolean diverged)                                                                                                                       |

## 8. Proof

- **Fixtures.** `conformance/php` is a Composer project pinning the package and `illuminate/view` 12.75, the
  newest Laravel line the package declares support for; Blade's echo and extension code is unchanged in 13.
  Its generator boots the real service provider against Laravel's `BladeCompiler`, compiles and renders each
  case, and records the compiled PHP and the output or the error. Four groups, 351 cases: direct calls to the
  built-ins, name resolution, the compiler's string transform, and rendered echoes. Each echo case that has an
  equivalent in the Rust dialect carries it as `rust`.
- **Conformance tests** run the `rust` templates through an environment with the filters registered and
  compare the output, or that both fail. `conformance/fixtures/differences.json` lists each deliberate
  difference with the port's expected output; a test also checks that PHP's recorded output for that case is
  still what the entry describes.
- **Unit tests** for the pipe parser: every rule in section 3, with closures, `match` patterns, nested calls
  and comments.
- **Fuzzing.** The pipe parser is fuzzed from a corpus of the fixture templates and the tricky sources, with
  the invariant that a source without a top-level pipe is returned unchanged.
- **Laravel.** An integration test boots a provider that registers a filter and renders a view through the
  application's engine.

## 9. Security

`security_sensitive = true`, as for the engine: the transform parses template source into expressions. The
threat model follows the engine's: templates are code, data is untrusted. The guarantees are that a filter
returns plain text unless a custom filter says otherwise, that data never reaches the rewritten source, and
that a filter name is emitted only as a string literal. A custom filter is application code and may return
trusted HTML on purpose; the README says so.

## 10. Order of work

1. Fixtures from the pinned image, the matrix with every row `planned`.
2. The pipe parser and its unit tests.
3. The registry, the conversions and the seven built-ins, against the `filters` fixtures.
4. The echo transform behind the oxblade branch, then the conformance tests and `differences.json`.
5. The Laravel provider and its test; the quick start.
6. README and docs, with the prose reviewed by a separate delegate.
7. `scripts/kit ci`, the release audits, and the release once oxblade ships `echo_source`.

## 11. Questions for the review

1. Is `Registration` the right identity for the transform, and should the crate export it as a constant?
2. Should the pipe helper be visible as `oxblade_filters::pipe` in templates, or hidden behind a name that
   cannot be written in a template?
3. Is `Error::ReservedFilter` the right call where PHP is silent?
4. Does the boolean difference belong in the port, or should `pipe` convert a boolean to PHP's string?
5. Is anything missing from the differences, or claimed as a difference that is really a gap?
