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
   transform's output consists of the helper names, string literals for filter names, and copies of the input.
2. **A filter name cannot inject an expression.** The parser accepts an ASCII identifier only and emits it
   inside a string literal (`pipe.rs` unit tests: a name with a quote, a backslash or a space is rejected).
3. **The value and the arguments are copied as written.** They are parsed by the engine exactly as the
   author wrote them, inside one extra pair of parentheses around the value. The transform adds no text
   that the author did not write, apart from the helper names and the quoted names.
4. **A filter returns plain text unless application code says otherwise.** The built-ins and the engine's
   `str::` functions return strings, numbers or booleans, which the echo escapes. A custom filter is
   application code and may return `Value::html`; that is the application's decision, the same as
   registering a helper that does. The README says so.
5. **Data stays data through the chain.** A string that contains `|`, `{{`, HTML or a NUL is a value from the
   first filter to the echo; the fixtures include such a value (`value-pipe-arrives-in-data`) and the
   engine's escaping applies at the echo.
6. **Name resolution is closed.** A name resolves to a built-in, to a filter the application registered, or
   to a `Str` method in a fixed table. It never calls an arbitrary helper of the environment. An unknown
   name is a render error whose message is the name.
7. **Work is bounded.** The pipe parser makes one pass over the echo's source: linear time and memory, no
   backtracking. The lowering grows the source by a constant amount per filter. The engine caps a
   transformed echo at 8 MiB and expression nesting at 96 levels, so an echo with more filters than that
   fails to compile. The seven built-ins do work linear in their input.
8. **The `str::` functions keep the engine's call limits.** They run through the engine's formatting
   dispatch with its default limits: 8 MiB of output, 100 000 expansions and a depth of 64 per call. A
   helper has no access to the render's budget, so a filter such as `repeat` is bounded by those limits and
   not by the request's allowance. This is a known limit of the extension point and is documented here and
   in the README; it is the same bound any application helper gets.

## Reserved names

The transform emits calls to two helpers with fixed names, `oxblade_filters::pipe` and
`oxblade_filters::echo`, and the crate registers them on the environment. Application code that registers a
helper of the same name replaces them, and a template's `@use` can alias the first segment of that path.
Both are trusted code, so no boundary is crossed; the names are documented as reserved.

## Out of scope

- Sanitizing HTML: no filter accepts or produces markup on purpose, and the engine escapes what an echo
  prints.
- Untrusted template authors: a template can already call any registered helper and read every value.
- The PHP package's own regular expressions: they are not used. The fixtures show where they mis-parse, and
  the port does not reproduce those cases.
