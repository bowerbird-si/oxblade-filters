# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case in `cases/` through
conedevelopment/blade-filters and writes the results to `fixtures/`. The Rust tests compare the package's
output with those fixtures.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project that pins conedevelopment/blade-filters v1.2.0 and Laravel 12.75
├── fixtures/    PHP's output, generated and committed, with provenance
└── generate.sh  the regeneration command named in parity.toml
```

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

On a machine without Docker, `scripts/kit parity regenerate --local` runs the same command with the PHP on
`PATH`. The committed fixtures come from PHP 8.4.27, which is also the image's PHP; CI compares them in
the image.

Never edit a fixture by hand. The php-parity skill describes cases, diffs and differences from PHP.

## How the oracle runs

`php/` is a Laravel application in miniature. For every template case the generator boots a fresh application
whose base path is `php/`; Composer's package discovery registers the package's service provider, which
registers the compiler extension, exactly as in an application that required the package. The generator fails
if the provider was not discovered. The template is written to a view file and rendered through the view
factory, so Blade's whitespace rules, `e()` and Laravel's error handler all take part. Direct calls to the
filters and the compiler transform run under the same application, which supplies the error handler:
warnings and notices become exceptions, as they do in a Laravel application, and deprecations are ignored.

The environment is fixed: UTC, locale `C`, `precision` 14, English, and a clock frozen at
`2026-12-04 10:00:00 UTC`. The image that regenerates the fixtures installs `intl`, which is not in it
by default, because `Str::plural` needs it to put a count in front of its result. A local PHP needs the
same extension to give the same bytes.

## Cases

One JSON file per group in `cases/`, with one case per line:

| Group      | What a case holds                                                                  | Fixture holds                                           |
| ---------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------- |
| `filters`  | `call` and `args`: a direct call to one built-in filter                            | the PHP type and the string, or the error               |
| `resolve`  | `call` and `args`: a direct call that resolves a name through `BladeFilters`        | the string, or the error                                |
| `str`      | `call` and `args`: a direct call that reaches a `Str` method                       | the string, another type, or the error                  |
| `compile`  | `template`: the compiler transform on its own                                       | the transformed template, or the error                  |
| `echo`     | `template`, and optionally `data`, `macros`, `render` and `rust`                    | the HTML or the error                                   |

- A direct call is `BladeFilters::name(value, arguments…)`: the value is the first argument, as it is in
  a template.
- `data` is merged over the group's `defaults.data`. A value written `{"$object": …}` is an object in PHP.
- `macros` names the macros the case defines: `blade-exclaim`, `blade-wrap`, `blade-slug-override`,
  `blade-trim-shadow` and `str-shout`. They are removed after the case.
- `render: false` records nothing: the case shows that Blade accepts the template.
- `rust` is the same template in the Rust dialect, when it has one. The conformance tests render it.
- `throws` names the error the case expects, by its short class name; `throws_message` names a part of
  its message. Any other outcome, or an unexpected error in a case that names none, fails the
  regeneration, which reports every failing case at once and writes no fixture then.

`[fixtures] count` in `parity.toml` is the number of cases across the five fixture files.
`fixtures/str-methods.json` is not a case file: the oracle lists `Str`'s static methods and their
parameters there, as a design vector, and a test checks the port's table of `Str` filters against it.

## Differences

`fixtures/differences.json` is hand-maintained: it is listed under `[regenerate] hand_maintained` and the
generator never writes it. Per group and case, an entry holds PHP's output, the output of the port where
it differs, and the reason. `crates/oxblade-filters/tests/conformance.rs` checks the port against that
output, and checks that PHP's recorded output is still what the entry says. An entry whose output equals
PHP's own is stale and fails the test, and so is a case that differs without an entry.
