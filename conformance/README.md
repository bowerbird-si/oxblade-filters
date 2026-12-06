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
`2026-12-04 10:00:00 UTC`.

## Cases

One JSON file per group in `cases/`, with one case per line:

| Group      | What a case holds                                                                  | Fixture holds                                           |
| ---------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------- |
| `filters`  | `call` and `args`: a direct call to one built-in filter                            | the PHP type and the string, or the error               |
| `resolve`  | `call` and `args`: a direct call that resolves a name through `BladeFilters`        | the string, or the error                                |
| `compile`  | `template`: the compiler transform on its own                                       | the transformed template, or the error                  |
| `echo`     | `template`, and optionally `data`, `macros`, `render` and `rust`                    | the compiled PHP, then the HTML or the error            |

- `data` is merged over the group's `defaults.data`. A value written `{"$object": …}` is an object in PHP.
- `macros` names the macros the case defines: `blade-exclaim`, `blade-wrap`, `blade-slug-override`,
  `blade-trim-shadow` and `str-shout`. They are removed after the case.
- `render: false` records the compiled PHP only.
- `rust` is the same template in the Rust dialect, when it has one. The conformance tests render it.
- `throws` names the error the case expects, by its short class name. Any other outcome, or an unexpected
  error in a case that names none, fails the regeneration.

`[fixtures] count` in `parity.toml` is the number of cases across the four fixture files.

## Differences

`fixtures/differences.json` is hand-maintained: it is listed under `[regenerate] hand_maintained` and the
generator never writes it. Each entry names a case, the output of the port where it differs from PHP, and the
reason. The conformance tests check the port against that output, and check that PHP's recorded output is
still what the entry says.
