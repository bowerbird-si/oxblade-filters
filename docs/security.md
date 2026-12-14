# Security

Compile-time rewriting, HTML escaping, filter bounds and application responsibilities in oxblade-filters.

The model follows [oxblade's](https://github.com/bowerbird-si/oxblade/blob/main/design/threat-model.md):
templates are code, view data is untrusted, and the engine is no sandbox for template authors. The
full model is in [`design/threat-model.md`](../design/threat-model.md).

## Trust boundaries

| Input | Trust | Where it goes |
| --- | --- | --- |
| Template source, including the text between `{{` and `}}` | Trusted: code the application deploys | The pipe parser, when the template compiles |
| View data that an echo reads | Untrusted | The value of a filter, when the template renders |
| Filter arguments written in the template | Trusted as code; untrusted when they read view data | The arguments of a filter |
| Filter names written in the template | Trusted | Name resolution; never evaluated as code |
| A custom filter | Trusted: application code | Runs with the value and the arguments |
| The filter registry | Trusted: built before the first render | Read when the template renders |

## What the package enforces

Each line names the test or the fuzz target that pins it.

1. **View data never becomes template source or code.** The transform runs when the template compiles,
   on source text only. Data reaches a filter as a `Value` and leaves as a `Value`. A string that
   contains `|`, `{{`, HTML and a NUL is a value from the first filter to the echo
   (`conformance/cases/echo.json#value-hostile-text-in-data`).
2. **A filter name cannot carry an expression.** The parser accepts an ASCII word that does not start
   with a digit, and emits it inside a string literal. A name with a quote, a backslash or a space is a
   compile error (`crates/oxblade-filters/tests/pipe.rs::a_filter_name_is_an_ascii_word_that_does_not_start_with_a_digit`).
3. **The value and the arguments are copied as they are written**, inside one extra pair of parentheses
   around the value. The lowering adds the helper names, a quoted copy of each filter name and the
   punctuation of the calls, and nothing else. A test compares every byte of the lowered source on a
   grid of values, filters and arguments
   (`crates/oxblade-filters/tests/pipe.rs::the_lowering_is_exact_on_generated_chains`). The fuzz target
   compares the characters of the lowered source with those of the input, without punctuation and
   blanks, on every input that has no comment marker (`fuzz/fuzz_targets/pipe.rs`).
4. **The echo escapes plain-text results.** The built-ins and the `Str` methods return strings,
   numbers or booleans, which the echo escapes as any echo does, even `markdown`
   (`conformance/cases/echo.json#escape-markup-in-value`,
   `conformance/cases/echo.json#str-markdown-echo`).
5. **Name resolution is closed.** A name resolves to a built-in, to a filter the application registered,
   or to a `Str` method in a fixed table. It never calls an arbitrary function of the environment. An
   unknown name is a render error whose message is the name.
6. **Work is bounded.** The parser makes one pass over the echo's source, and the lowering writes the
   source once, so both take time linear in the length of the echo. The engine caps a transformed echo
   at 8 MiB and expression nesting at 96 levels, so an echo with more filters than that fails to
   compile. The seven built-ins do work linear in their input.
7. **The date reader cannot fail on view data.** It reads the value of `date` as text and gives the
   epoch for anything it does not read. A fuzz target runs it on arbitrary input
   (`fuzz/fuzz_targets/date.rs`).

## HTML purification

The opt-in `purify` filter returns trusted HTML after the sanitizer succeeds. Insert the fragment
only into the body of an HTML element such as `<div>`. Keep it out of `<script>`, `<style>`, URL
attributes and all other attribute values, including unquoted attributes. The sanitizer applies an
HTML fragment policy. The template author chooses the insertion context.

Configure policies in trusted application code and select their names in trusted templates. An
unknown profile, invalid input or argument, unavailable Laravel service, or sanitizer error
fails the render without emitting the input.

## What the application must still do

- **A custom filter is your code.** It may return `Value::html`, which the echo prints without escaping.
  Return it only for HTML you made or sanitized yourself, and never for a string that came from view
  data. `markdown` and `inlineMarkdown` return HTML as plain text, which the echo escapes; to render
  it, pass the result to `purify` and place the echo in an HTML element body.
- **`Str` methods run with the engine's default call limits**: 100 000 expansions and a depth of 64 per
  call, and an output of 8 MiB for the operations that charge it, such as `repeat`, padding and the
  collection functions. Not every result is checked against the output limit: `toBase64` returns a
  string a third larger than its input. A helper has no access to the render's work budget, so a filter
  such as `repeat` is bounded by those limits and not by the request's allowance. That is the same bound
  any application helper gets, and a template author is trusted code here.
- **Two helper names are reserved, in the environment and in view data.** `oxblade_filters::pipe` and
  `oxblade_filters::echo` are registered on the environment. Application code that registers a helper
  of one of these names after the package's registration replaces it, and a template's `@use` can alias
  the first segment of those names. The engine also looks a helper's whole name up in the view's data
  before it calls it, so a value under the key `oxblade_filters::pipe` or `oxblade_filters::echo` takes
  the call's place. Keep the names free, and do not forward arbitrary top-level keys into view data.
- **Dates are formatted in UTC.** The port has no clock for relative dates, so `+1 day` gives the epoch.
  Compute a relative date in the application, where the clock and the timezone are yours to choose.

## Reporting a vulnerability

Report privately: see [SECURITY.md](../SECURITY.md). Do not open a public issue.
