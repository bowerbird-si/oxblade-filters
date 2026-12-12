//! The filter registry: PHP's `Macroable` API, the order a name resolves in, and what a filtered echo prints.
#![cfg(feature = "blade")]
// Test code may unwrap and expect.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use oxblade::{
    engine::Environment,
    error::{Error as EngineError, ErrorKind},
    loader::MemoryLoader,
    value::{Value, ValueMap},
};
use oxblade_filters::{Error, Filters, blade::register, php};

fn shout<'v>(value: &Value<'v>, _: &[Value<'v>]) -> oxblade_filters::Result<Value<'v>> {
    Ok(Value::string(format!("{}!", php::text(value)?.to_uppercase())))
}

/// A macro with two parameters that have defaults, as the oracle's `wrap`.
fn wrap<'v>(value: &Value<'v>, args: &[Value<'v>]) -> oxblade_filters::Result<Value<'v>> {
    let argument = |position: usize, default: &str| match args.get(position) {
        Some(argument) => php::text(argument),
        None => Ok(default.to_owned()),
    };
    Ok(Value::string(format!(
        "{}{}{}",
        argument(0, "[")?,
        php::text(value)?,
        argument(1, "]")?
    )))
}

/// A filter applied the way a template applies it: the value first, then the arguments.
fn apply<'a>(filters: &Filters, name: &str, value: &'a str, args: &[Value<'a>]) -> String {
    filters
        .apply(name, &Value::string(value), args)
        .unwrap()
        .display()
        .unwrap()
}

/// A template rendered with the filters registered on its environment.
fn render(filters: &Filters, template: &str) -> Result<String, EngineError> {
    let views = MemoryLoader::new().view("page", template);
    register(Environment::builder(views), Arc::new(filters.clone()))
        .build()
        .render("page", ValueMap::new())
}

/// PHP: `BladeFilters::macro($name, $macro)`.
#[test]
fn a_registered_filter_runs_under_its_name() {
    let mut filters = Filters::new();
    filters.register("shout", shout).unwrap();
    assert_eq!(apply(&filters, "shout", "hi", &[]), "HI!");
    assert!(filters.contains("shout"));
    assert!(!Filters::new().contains("shout"));
}

/// PHP: `BladeFilters::macro` replaces a macro that has the same name.
#[test]
fn registering_a_name_again_replaces_the_filter() {
    let mut filters = Filters::new();
    filters
        .register("f", |value: &Value, _: &[Value]| {
            Ok(Value::string(format!("first {}", php::text(value)?)))
        })
        .unwrap();
    filters
        .register("f", |value: &Value, _: &[Value]| {
            Ok(Value::string(format!("second {}", php::text(value)?)))
        })
        .unwrap();
    assert_eq!(apply(&filters, "f", "x", &[]), "second x");
}

/// A macro named like a built-in is refused: PHP ignores it, because its built-in wins, and the built-in runs.
#[test]
fn a_builtin_s_name_is_reserved() {
    for name in [
        "trim", "TRIM", "Trim", "currency", "date", "substr", "ucfirst", "lcfirst", "reverse", "hasMacro",
        "HASMACRO",
    ] {
        let error = Filters::new().register(name, shout).unwrap_err();
        assert_eq!(error, Error::ReservedFilter(name.to_owned()), "{name}");
        assert_eq!(
            error.to_string(),
            format!("filter `{name}` is built in and cannot be replaced")
        );
    }
    assert_eq!(apply(&Filters::new(), "TRIM", " a ", &[]), "a");
}

/// PHP: a macro's parameters, with defaults, read from the filter's arguments; an extra argument is ignored.
#[test]
fn a_filter_reads_its_arguments_and_their_defaults() {
    let mut filters = Filters::new();
    filters.register("wrap", wrap).unwrap();
    assert_eq!(apply(&filters, "wrap", "x", &[]), "[x]");
    assert_eq!(apply(&filters, "wrap", "x", &[Value::string("(")]), "(x]");
    assert_eq!(
        apply(
            &filters,
            "wrap",
            "x",
            &[Value::string("("), Value::string(")"), Value::string("!")]
        ),
        "(x)"
    );
    assert_eq!(render(&filters, "{{ 'x' | wrap:'<' }}").unwrap(), "&lt;x]");

    // A list is no text: the error is the conversion's, because the filter made it.
    let error = filters.apply("wrap", &Value::List(Vec::new()), &[]).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Render);
    assert_eq!(error.to_string(), "expects a string, got array");
}

/// PHP: `BladeFilters::hasMacro($name)`: a macro matches its name exactly.
#[test]
fn contains_answers_for_the_registered_name_only() {
    let mut filters = Filters::new();
    filters.register("shout", shout).unwrap();
    assert!(filters.contains("shout"));
    assert!(!filters.contains("Shout"));
    assert!(!filters.contains("upper"));
}

/// PHP: `BladeFilters::mixin($mixin, $replace = true)`.
#[test]
fn extend_adds_another_registry_s_filters() {
    let mut mixin = Filters::new();
    mixin.register("shout", shout).unwrap();
    mixin
        .register("f", |value: &Value, _: &[Value]| {
            Ok(Value::string(format!("mixin {}", php::text(value)?)))
        })
        .unwrap();

    let mut filters = Filters::new();
    filters
        .register("f", |value: &Value, _: &[Value]| {
            Ok(Value::string(format!("own {}", php::text(value)?)))
        })
        .unwrap();
    filters.extend(&mixin, false);
    assert_eq!(apply(&filters, "f", "x", &[]), "own x", "kept");
    assert_eq!(apply(&filters, "shout", "x", &[]), "X!", "added");

    filters.extend(&mixin, true);
    assert_eq!(apply(&filters, "f", "x", &[]), "mixin x", "replaced");
}

/// PHP: `BladeFilters::flushMacros()`.
#[test]
fn clear_removes_every_filter() {
    let mut filters = Filters::new();
    filters.register("shout", shout).unwrap();
    filters.clear();
    assert!(!filters.contains("shout"));
    assert_eq!(
        filters
            .apply("shout", &Value::string("x"), &[])
            .unwrap_err()
            .to_string(),
        "shout"
    );
}

/// `BladeFilters::__callStatic`: a macro runs before the `Str` method of the same name, and matches its name
/// exactly; `Str` methods match without regard to letter case.
#[test]
fn a_name_resolves_to_a_macro_before_the_str_method() {
    let mut filters = Filters::new();
    filters
        .register("slug", |value: &Value, _: &[Value]| {
            Ok(Value::string(format!("macro:{}", php::text(value)?)))
        })
        .unwrap();
    assert_eq!(apply(&filters, "slug", "a b", &[]), "macro:a b");
    assert_eq!(apply(&filters, "SLUG", "a b", &[]), "a-b");
    assert_eq!(apply(&filters, "Slug", "a b", &[]), "a-b");
}

/// `BladeFilters::__callStatic` throws `MissingBladeFilterException`, whose message is the name.
#[test]
fn a_missing_filter_is_a_render_error_that_names_it() {
    for name in ["nope", "strtolower", "Exclaim", "slugify"] {
        let error = Filters::new().apply(name, &Value::string("a"), &[]).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Render, "{name}");
        assert_eq!(error.to_string(), name);
        assert_eq!(error.help, None, "{name}");
    }
}

/// A `Str` method that is no filter here is a missing filter too, and the error's help says why.
#[test]
fn a_str_method_that_is_no_filter_says_why() {
    let error = Filters::new()
        .apply("macro", &Value::string("x"), &[])
        .unwrap_err();
    assert_eq!(error.to_string(), "macro");
    assert_eq!(
        error.help.as_deref(),
        Some("`macro` is not a filter here: it changes the registry.")
    );
    for name in ["FLUSHMACROS", "random", "uuid7", "toStringOr"] {
        let error = Filters::new().apply(name, &Value::string("x"), &[]).unwrap_err();
        assert_eq!(error.to_string(), name);
        assert!(
            error
                .help
                .as_ref()
                .is_some_and(|help| help.contains("is not a filter here")),
            "{name}: {:?}",
            error.help
        );
    }
}

/// `{{ 'name' | hasMacro }}`: PHP answers for a registered macro, and false for any other value.
#[test]
fn has_macro_answers_as_a_filter() {
    let mut filters = Filters::new();
    filters.register("shout", shout).unwrap();
    for (name, value, answer) in [
        ("hasMacro", "shout", true),
        ("HASMACRO", "shout", true),
        ("hasMacro", "Shout", false),
    ] {
        assert!(
            matches!(
                filters.apply(name, &Value::string(value), &[]).unwrap(),
                Value::Bool(result) if result == answer
            ),
            "{name} {value}"
        );
    }
    assert!(matches!(
        filters.apply("hasMacro", &Value::Int(1), &[]).unwrap(),
        Value::Bool(false)
    ));
    assert_eq!(render(&filters, "{{ 'shout' | hasMacro }}").unwrap(), "1");
}

/// A filter's result keeps its type through the chain, as in PHP.
#[test]
fn a_value_keeps_its_type_through_the_chain() {
    let mut filters = Filters::new();
    filters
        .register("flag", |_: &Value, _: &[Value]| Ok(Value::Bool(true)))
        .unwrap();
    filters
        .register("count", |_: &Value, _: &[Value]| Ok(Value::Int(3)))
        .unwrap();
    filters
        .register("describe", |value: &Value, _: &[Value]| {
            Ok(Value::string(if php::truthy(value) { "yes" } else { "no" }))
        })
        .unwrap();
    assert!(matches!(
        filters.apply("flag", &Value::Null, &[]).unwrap(),
        Value::Bool(true)
    ));
    assert!(matches!(
        filters.apply("count", &Value::Null, &[]).unwrap(),
        Value::Int(3)
    ));
    assert_eq!(render(&filters, "{{ 'x' | flag | describe }}").unwrap(), "yes");
    assert_eq!(render(&filters, "{{ 'x' | count | describe }}").unwrap(), "yes");
    assert_eq!(render(&filters, "{{ '' | flag }}").unwrap(), "1");
    assert_eq!(render(&filters, "{{ '' | count | upper }}").unwrap(), "3");
}

/// A date the reader cannot read gives the epoch, whatever bytes it holds. View data is untrusted: an
/// offset that starts with a multibyte character used to unwind the render.
#[test]
fn a_date_the_reader_cannot_read_gives_the_epoch() {
    let filters = Filters::new();
    for input in ["2024-01-01 10:00é", "1999-12-31T23:59:59+é", "1999-12-31é", "+"] {
        let dated = filters.apply("date", &Value::string(input), &[]).unwrap();
        assert_eq!(dated.display().unwrap(), "1970-01-01", "{input:?}");
    }
    let views = MemoryLoader::new().view("page", "{{ input | date }}");
    let environment = register(Environment::builder(views), Arc::new(filters)).build();
    let mut data = ValueMap::new();
    data.insert("input".to_owned(), Value::string("2024-01-01 10:00é"));
    assert_eq!(environment.render("page", data).unwrap(), "1970-01-01");
}

/// PHP reads an integer written with digits only exactly, and allows its own whitespace around a number.
#[test]
fn an_integer_string_is_read_exactly() {
    for (text, integer) in [
        ("9007199254740993", 9_007_199_254_740_993),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
        (" 2 ", 2),
        ("\t2\n", 2),
        ("\u{b}2\u{c}", 2),
        ("1.9", 1),
        ("1e3", 1000),
    ] {
        assert_eq!(php::integer(&Value::string(text)), Ok(integer), "{text:?}");
    }
    let expected = Err(Error::Conversion("expects an integer, got string".to_owned()));
    for text in ["\u{a0}2", "2\u{a0}", "1x", "", "9223372036854775808"] {
        assert_eq!(php::integer(&Value::string(text)), expected, "{text:?}");
    }
}

/// A template that needs no filter renders as it does without the package: `??` expects an expression, so
/// the closure after it is not split into filters.
#[test]
fn a_filter_free_echo_with_a_coalesce_still_renders() {
    assert_eq!(render(&Filters::new(), "{{ 'kept' ?? |x|x }}").unwrap(), "kept");
}

/// The echo reads the last filter's result the way PHP echoes it.
#[test]
fn the_echo_reads_the_last_result_as_php_does() {
    // A filter builds its result for the lifetime of the value it receives: `Value` is invariant in it.
    #[derive(Clone, Copy)]
    enum Kind {
        Null,
        Yes,
        No,
        Integer,
        Float,
        String,
        Html,
    }
    fn make<'v>(kind: Kind) -> Value<'v> {
        match kind {
            Kind::Null => Value::Null,
            Kind::Yes => Value::Bool(true),
            Kind::No => Value::Bool(false),
            Kind::Integer => Value::Int(-7),
            Kind::Float => Value::Float(17.99),
            Kind::String => Value::string("<b>&'\""),
            // A custom filter is application code and may return trusted HTML.
            Kind::Html => Value::html("<b>"),
        }
    }
    for (name, kind, html) in [
        ("null", Kind::Null, ""),
        ("true", Kind::Yes, "1"),
        ("false", Kind::No, ""),
        ("integer", Kind::Integer, "-7"),
        ("float", Kind::Float, "17.99"),
        ("string", Kind::String, "&lt;b&gt;&amp;&#039;&quot;"),
        ("html", Kind::Html, "<b>"),
    ] {
        let mut filters = Filters::new();
        filters
            .register("value", move |_: &Value, _: &[Value]| Ok(make(kind)))
            .unwrap();
        assert_eq!(render(&filters, "{{ 'x' | value }}").unwrap(), html, "{name}");
    }

    let mut filters = Filters::new();
    filters
        .register("list", |_: &Value, _: &[Value]| Ok(Value::List(Vec::new())))
        .unwrap();
    assert_eq!(
        render(&filters, "{{ 'x' | list }}").unwrap_err().kind,
        ErrorKind::Render
    );
    let error = render(&filters, "{{ 'x' | list | upper }}").unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("filter `upper`: expects a string, got array"),
        "{error}"
    );
}

/// The two helpers are reserved names: a template can call them, as the lowering does.
#[test]
fn the_helpers_are_reserved_names() {
    let filters = Filters::new();
    assert_eq!(
        render(&filters, "{{ oxblade_filters::pipe('a', 'upper') }}").unwrap(),
        "A"
    );
    assert_eq!(
        render(&filters, "{{ oxblade_filters::echo('a', 'upper') }}").unwrap(),
        "A"
    );
    let error = render(&filters, "{{ oxblade_filters::echo('a') }}").unwrap_err();
    assert_eq!(error.kind, ErrorKind::Render);
    assert!(
        error.to_string().starts_with("a filter takes a value and a name"),
        "{error}"
    );
}

/// Without the registration an echo with a pipe is the engine's to reject.
#[test]
fn nothing_is_registered_without_the_registration() {
    let views = MemoryLoader::new().view("page", "{{ 'a' | upper }}");
    let error = Environment::builder(views)
        .build()
        .render("page", ValueMap::new())
        .unwrap_err();
    assert_ne!(error.kind, ErrorKind::Render);
}

/// Directive arguments are opaque to the engine: an echo written there passes on as text. A pipe in an
/// argument is the engine's to reject, so an argument calls the engine's function instead.
#[test]
fn an_echo_inside_directive_arguments_is_left_alone() {
    let filters = Filters::new();
    let page = |argument: &str| {
        let views = MemoryLoader::new()
            .view("page", format!("@include('partial', {argument})"))
            .view("partial", "[{{ k }}]");
        register(Environment::builder(views), Arc::new(filters.clone()))
            .build()
            .render("page", ValueMap::new())
    };
    assert_eq!(
        page("{ 'k': \"{{ 'a' | upper }}\" }").unwrap(),
        "[{{ &#039;a&#039; | upper }}]"
    );
    assert_eq!(page("{ 'k': str::upper('a') }").unwrap(), "[A]");
    assert_ne!(page("{ 'k': 'a' | upper }").unwrap_err().kind, ErrorKind::Render);
}

#[test]
fn expression_keywords_can_name_filters_in_a_chain() {
    let mut filters = Filters::new();
    for keyword in ["if", "match", "as", "in", "else"] {
        filters.register(keyword, wrap).unwrap();
    }
    for keyword in ["if", "match", "as", "in", "else"] {
        let template = format!("{{{{ 'abc' | /* alias */ {keyword} | upper }}}}");
        assert_eq!(render(&filters, &template).unwrap(), "[ABC]", "{keyword}");
        let template = format!("{{{{ 'abc' | {keyword}:'(', ')' | upper }}}}");
        assert_eq!(render(&filters, &template).unwrap(), "(ABC)", "{keyword}");
    }
}
