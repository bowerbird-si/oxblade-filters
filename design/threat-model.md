# Pipe filters threat model

oxblade-filters adds pipe filters to escaped echoes: `{{ name | trim | upper }}`. It has two parts that
touch untrusted things: a transform that reads template source at compile time, and helpers that pass view
data through filters at render time. The model follows the engine's
([oxblade's threat model](https://github.com/bowerbird-si/oxblade/blob/main/design/threat-model.md)):
templates are code, view data is untrusted, and the engine is not a sandbox for template authors.

## Assets and trust levels

| Input | Trust | Where it goes |
| --- | --- | --- |
| Template source, including the text between `{{` and `}}` | Trusted: code the application deploys | The pipe parser, at compile time |
| View data that an echo reads | Untrusted | The value of a filter, at render time |
| Filter arguments written in the template | Trusted as code; untrusted when they read view data | The arguments of a filter |
| Filter names written in the template | Trusted | Name resolution; never evaluated as code |
| A custom filter | Trusted: application code | Runs with the value and the arguments |
| The filter registry | Trusted: built at boot | Read at render time; immutable while rendering |

## What must hold

Each line names the test or review that pins it.

1. **View data never becomes template source or code.** The transform runs at compile time on source text
   only. Data reaches a filter as a `Value` and leaves as a `Value`. The fuzz target checks that the
   lowered source consists of the helper names, quoted copies of the filter names and copies of the input
   (`fuzz/fuzz_targets/pipe.rs`).
2. **A filter name cannot inject an expression.** The parser accepts an ASCII word that does not start
   with a digit, and emits it inside a string literal
   (`crates/oxblade-filters/tests/pipe.rs::a_filter_name_is_an_ascii_word_that_does_not_start_with_a_digit`).
3. **The value and the arguments are copied as written.** They are parsed by the engine exactly as the
   author wrote them, inside one extra pair of parentheses around the value. The transform adds no text
   that the author did not write, apart from the helper names and the quoted names. The fuzz target
   checks it exactly: with the bars, the colons, the punctuation and the blanks removed from the lowered
   source and from the input, the characters are the same and in the same order, and the lowered source
   has two more quotes per filter.
4. **A filter returns plain text unless application code says otherwise.** The built-ins and the engine's
   `str::` functions return strings, numbers or booleans, which the echo escapes; `markdown` returns its
   HTML as text, as PHP does (`conformance/cases/echo.json#str-markdown-echo`). A custom filter is
   application code and may return `Value::html`; that is the application's decision, the same as
   registering a helper that does. `docs/security.md` says so.
5. **Data stays data through the chain.** A string that contains `|`, `{{`, HTML or a NUL is a value from the
   first filter to the echo; the fixtures include such a value
   (`conformance/cases/echo.json#value-pipe-arrives-in-data`) and the engine's escaping applies at the echo.
6. **Name resolution is closed.** A name resolves to a built-in, to a filter the application registered, or
   to a `Str` method in a fixed table. It never calls an arbitrary helper of the environment. An unknown
   name is a render error whose message is the name; for a `Str` method the port refuses, the error's
   help says why
   (`crates/oxblade-filters/tests/registry.rs::a_str_method_that_is_no_filter_says_why`).
7. **Work is bounded.** The pipe parser makes one pass over the echo's source: linear time and memory, no
   backtracking. The lowering grows the source by a fixed amount per filter
   (`crates/oxblade-filters/tests/pipe.rs::the_lowering_adds_a_fixed_amount_per_filter`). The engine caps a
   transformed echo at 8 MiB and expression nesting at 96 levels, so an echo with more filters than that
   fails to compile. The seven built-ins do work linear in their input.
8. **The `str::` functions keep the engine's call limits.** They run through the engine's formatting
   dispatch with its default limits: 8 MiB of output, 100 000 expansions and a depth of 64 per call. A
   helper has no access to the render's budget, so a filter such as `repeat` is bounded by those limits and
   not by the request's allowance. This is a known limit of the extension point and is documented in
   `docs/security.md`; it is the same bound any application helper gets.

## Fuzzing

`fuzz/fuzz_targets/pipe.rs` runs `pipe::rewrite` on arbitrary echo sources, from a corpus of 270 seeds:
the echo sources of the conformance cases and the sources in the plan's tables. It checks that the
parser never panics, the two invariants of lines 1 and 3, and that the lowered source grows by a fixed
amount per filter. The exact check of line 3 runs on sources without a comment, because a comment
after a filter name is dropped.

Runs on 10 Dec 2026, with `nightly-2026-11-15`:
`cargo fuzz run pipe -- -max_total_time=300 -timeout=25` made 5,538,271 executions and found no crash.
A first run, before the fix, found one defect: an echo with a non-ASCII character that starts no word,
such as a no-break space, never finished compiling. It is fixed, with a test
(`crates/oxblade-filters/tests/pipe.rs::a_non_ascii_character_that_starts_no_word_is_one_token`).

## Reserved names

The transform emits calls to two helpers with fixed names, `oxblade_filters::pipe` and
`oxblade_filters::echo`, and the crate registers them on the environment. Application code that registers
a helper of the same name after the package's registration replaces them, and a template's `@use` can
alias the first segment of that path. Both are trusted code, so no boundary is crossed; the names are
documented as reserved
(`crates/oxblade-filters/tests/laravel.rs::an_application_helper_of_the_reserved_name_wins`).

## Out of scope

- Sanitizing HTML: no filter accepts or produces markup on purpose, and the engine escapes what an echo
  prints.
- Untrusted template authors: a template can already call any registered helper and read every value.
- The PHP package's own regular expressions: they are not used. The fixtures show where they mis-parse, and
  the port does not reproduce those cases.
