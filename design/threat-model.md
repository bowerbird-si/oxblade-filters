# Pipe filters threat model

oxblade-filters adds pipe filters to escaped echoes: `{{ name | trim | upper }}`. It has three parts that
touch untrusted things: a transform that reads template source at compile time, a date reader that reads
view data, and helpers that pass view data through filters at render time. The model follows the
engine's ([oxblade's threat model](https://github.com/bowerbird-si/oxblade/blob/main/design/threat-model.md)):
templates are code, view data is untrusted, and the engine is not a sandbox for template authors.

## Assets and trust levels

| Input | Trust | Where it goes |
| --- | --- | --- |
| Template source, including the text between `{{` and `}}` | Trusted: code the application deploys | The pipe parser, at compile time |
| View data that an echo reads | Untrusted | The value of a filter, at render time; the date reader for `date` |
| Filter arguments written in the template | Trusted as code; untrusted when they read view data | The arguments of a filter |
| Filter names written in the template | Trusted | Name resolution; never evaluated as code |
| A custom filter | Trusted: application code | Runs with the value and the arguments |
| Purifier configuration and policy choices | Trusted: application configuration and template code | The HTML sanitizer |
| The filter registry | Trusted: built at boot | Read at render time; immutable while rendering |
| View data as a whole, including its keys | Untrusted | The engine looks a helper's name up in it before it calls the helper |

## What must hold

Each line names the test or the fuzz target that pins it.

1. **View data never becomes template source or code.** The transform runs at compile time on source text
   only. Data reaches a filter as a `Value` and leaves as a `Value`. A string with a bar, braces, HTML and
   a NUL in it stays data through the chain (`conformance/cases/echo.json#value-hostile-text-in-data`).
2. **A filter name cannot inject an expression.** The parser accepts an ASCII word that does not start
   with a digit, and emits it inside a string literal. A name with a quote, a backslash or a space is a
   compile error
   (`crates/oxblade-filters/tests/pipe.rs::a_filter_name_is_an_ascii_word_that_does_not_start_with_a_digit`).
3. **The value and the arguments are copied as written.** They are parsed by the engine exactly as the
   author wrote them, inside one extra pair of parentheses around the value. The lowering adds the
   helper names, a quoted copy of each filter name, and the punctuation of the calls, and nothing else.
   A test compares every byte of the lowered source with what it expects on a grid of values, filters
   and arguments (`crates/oxblade-filters/tests/pipe.rs::the_lowering_is_exact_on_generated_chains`).
   The fuzz target checks both arbitrary inputs and fuzz-driven generated chains (`fuzz/fuzz_targets/pipe.rs`):
   for arbitrary input that parses after lowering, it verifies the nested `oxblade_filters::echo` /
   `oxblade_filters::pipe` call AST, bounded output growth, and valid ASCII filter names even in the presence
   of comments; for fuzz-driven generated chains containing arbitrary escaped string literals, keyword filter
   names, comments, and 0–2 arguments per stage, it asserts exact byte-for-byte lowering equality and checks
   every filter name and argument count in the parsed AST.
4. **The text filters return plain text.** The built-ins and the engine's
   `str::` functions return strings, numbers or booleans, which the echo escapes; `markdown` returns its
   HTML as text, as PHP does (`conformance/cases/echo.json#str-markdown-echo`). A custom filter is
   application code and may return `Value::html`; that is the application's decision, the same as
   registering a helper that does. `docs/security.md` says so.
5. **Name resolution is closed.** A name resolves to a built-in, to a filter the application registered, or
   to a `Str` method in a fixed table. It never calls an arbitrary helper of the environment. An unknown
   name is a render error whose message is the name; for a `Str` method the port refuses, the error's
   help says why
   (`crates/oxblade-filters/tests/registry.rs::a_str_method_that_is_no_filter_says_why`).
6. **Work is bounded.** The pipe parser makes one pass over the echo's source, and the lowering writes
   the source once: time and memory linear in the length of the echo, no backtracking. The lowering
   grows the source by a fixed amount per filter
   (`crates/oxblade-filters/tests/pipe.rs::the_lowering_adds_a_fixed_amount_per_filter`). The engine
   caps a transformed echo at 8 MiB and expression nesting at 96 levels, so an echo with more filters
   than that fails to compile. The seven built-ins do work linear in their input.
7. **The date reader cannot fail on view data.** It reads the value of `date` as text, slices it only
   at ASCII bytes, and gives the epoch for anything it does not read
   (`crates/oxblade-filters/tests/registry.rs::a_date_the_reader_cannot_read_gives_the_epoch`,
   `fuzz/fuzz_targets/date.rs`).
8. **The `str::` functions keep the engine's call limits.** They run through the engine's formatting
   dispatch with its default limits: 100 000 expansions and a depth of 64 per call, and 8 MiB of output
   for the operations that charge it, such as `repeat`, padding and the collection functions. Not every
   result is checked against the output limit: `toBase64` returns a string a third larger than its
   input. A helper has no access to the render's budget, so a filter such as `repeat` is bounded by
   those limits and not by the request's allowance. This is a known limit of the extension point and is
   documented in `docs/security.md`; it is the same bound any application helper gets.

9. **Purification produces trusted HTML only for an HTML element body.** The opt-in `purify` filter
   applies the selected policy before returning `Value::Html`. An unknown profile, invalid argument
   or input type, unavailable service, or purifier error fails the render without returning the
   original HTML. The sanitizer has its own bounds on fragment size and tree complexity. The
   template author keeps sanitized HTML out of `<script>`, `<style>`, URLs and all attributes,
   including unquoted attributes. Configuration and policy selection are application decisions.
   The standalone and Laravel integration tests cover the sanitizer and error paths
   (`crates/oxblade-filters/tests/purifier.rs`, `crates/oxblade-filters/tests/laravel.rs`).

## Fuzzing

Two targets, each with a committed corpus of seeds: `fuzz/fuzz_targets/pipe.rs` runs `pipe::rewrite`
on arbitrary echo sources, from 270 seeds (the echo sources of the conformance cases and the sources
in the plan's tables), and `fuzz/fuzz_targets/date.rs` runs `filters::date` on arbitrary view data,
from 22 seeds (the formats the reader takes and the inputs it refuses). The date target checks that
the result is ten characters, `YYYY-MM-DD`, or an error, and that the output reads back to itself.

Runs on 10 Dec 2026, with `nightly-2026-11-15` and `-timeout=25`:

- `pipe`, `-max_total_time=300`: 5,538,271 executions, no crash. A first run before a fix found one
  defect: an echo with a non-ASCII character that starts no word, such as a no-break space, never
  finished compiling. It is fixed, with a test
  (`crates/oxblade-filters/tests/pipe.rs::a_non_ascii_character_that_starts_no_word_is_one_token`).
- `pipe` again after the one-pass lowering and the `??` rule, `-max_total_time=120`: 1,700,809
  executions, no crash.
- `date`, `-max_total_time=120`: 615,346 executions, no crash. The date reader was not fuzzed before
  the release audit: an offset that begins with a multibyte character unwound the render. It is fixed,
  with a test (line 7).

## Reserved names

The transform emits calls to two helpers with fixed names, `oxblade_filters::pipe` and
`oxblade_filters::echo`, and the crate registers them on the environment. Three things can take their
place; the names are documented as reserved:

- application code that registers a helper of the same name after the package's registration. This is
  trusted code, so no boundary is crossed
  (`crates/oxblade-filters/tests/laravel.rs::an_application_helper_of_the_reserved_name_wins`);
- a template's `@use`, which can alias the first segment of the path. A template is trusted code too.
- a value in the view's data under the helper's whole name, because the engine looks that name up in
  the view before it calls the helper. This one is untrusted data: an application that forwards
  arbitrary top-level keys into view data lets one of them fail the render of every filtered echo. That
  is a denial of service by data, not a leak, and the application avoids it by not forwarding such keys.
  `docs/security.md` says so.

## Out of scope

- Sanitizing URLs, CSS, JavaScript and attribute values as output contexts. `purify`
  sanitizes HTML element bodies.
- Untrusted template authors: a template can already call any registered helper and read every value.
- The PHP package's own regular expressions: they are not used. The fixtures show where they mis-parse,
  and the port does not reproduce those cases.
