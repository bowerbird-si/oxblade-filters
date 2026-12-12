//! The port against the output PHP recorded in `conformance/fixtures/`.
//!
//! A case matches when the port gives PHP's output, or the output `conformance/fixtures/differences.json`
//! names for it. An entry there counts only while PHP's recorded output is still what the entry says, and
//! only while the port needs it: an entry whose output equals PHP's own is stale and fails the test.

#![cfg(feature = "blade")]
// Test code may unwrap and expect.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

use oxblade::{
    engine::Environment,
    error::{Error as EngineError, Result as EngineResult},
    loader::MemoryLoader,
    region::Registration,
    value::{Value, ValueMap},
};
use oxblade_filters::{Filters, blade::register, filters, php, pipe};
use serde::Deserialize;
use serde_json::Value as Json;

/// PHP error classes that are the port's argument errors: a render error that names the filter.
const ARGUMENT_ERRORS: [&str; 4] = ["ArgumentCountError", "ErrorException", "TypeError", "ValueError"];

/// The component and the partial that template cases name.
const CONTEXT_VIEWS: [(&str, &str); 2] = [
    (
        "components.alert",
        "<div {{ attributes }}>{{ title }}{{ slot }}</div>",
    ),
    ("partial", "[{{ k }}]"),
];

/// A fixture group: a file of cases and the file PHP's output is recorded in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Filters,
    Resolve,
    Str,
    Compile,
    Echo,
}

impl Group {
    const ALL: [Self; 5] = [Self::Filters, Self::Resolve, Self::Str, Self::Compile, Self::Echo];

    fn name(self) -> &'static str {
        match self {
            Self::Filters => "filters",
            Self::Resolve => "resolve",
            Self::Str => "str",
            Self::Compile => "compile",
            Self::Echo => "echo",
        }
    }

    /// Whether a case calls a filter directly, as `BladeFilters::name(value, arguments…)`.
    fn is_direct(self) -> bool {
        matches!(self, Self::Filters | Self::Resolve | Self::Str)
    }

    /// The cases, and PHP's recorded output for each, by id.
    fn files(self) -> (Cases, HashMap<String, Row>) {
        let (cases, fixture) = match self {
            Self::Filters => (
                include_str!("../../../conformance/cases/filters.json"),
                include_str!("../../../conformance/fixtures/filters.json"),
            ),
            Self::Resolve => (
                include_str!("../../../conformance/cases/resolve.json"),
                include_str!("../../../conformance/fixtures/resolve.json"),
            ),
            Self::Str => (
                include_str!("../../../conformance/cases/str.json"),
                include_str!("../../../conformance/fixtures/str.json"),
            ),
            Self::Compile => (
                include_str!("../../../conformance/cases/compile.json"),
                include_str!("../../../conformance/fixtures/compile.json"),
            ),
            Self::Echo => (
                include_str!("../../../conformance/cases/echo.json"),
                include_str!("../../../conformance/fixtures/echo.json"),
            ),
        };
        let cases: Cases = serde_json::from_str(cases).unwrap();
        let fixture: Fixture = serde_json::from_str(fixture).unwrap();
        let rows = fixture
            .cases
            .into_iter()
            .map(|row| (row.id.clone(), row))
            .collect();
        (cases, rows)
    }
}

/// `conformance/cases/<group>.json`.
#[derive(Deserialize)]
struct Cases {
    #[serde(default)]
    defaults: Defaults,
    cases: Vec<Case>,
}

#[derive(Deserialize, Default)]
struct Defaults {
    #[serde(default)]
    data: Json,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    #[serde(default)]
    template: String,
    /// The same template in the Rust dialect, when it has one.
    #[serde(default)]
    rust: Option<String>,
    #[serde(default)]
    data: Json,
    #[serde(default)]
    macros: Vec<String>,
    #[serde(default)]
    call: Option<String>,
    #[serde(default)]
    args: Option<Vec<Json>>,
}

/// `conformance/fixtures/<group>.json`.
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Row>,
}

/// What PHP recorded for one case.
#[derive(Deserialize)]
struct Row {
    id: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    bytes: Option<String>,
    #[serde(default)]
    value: Option<Json>,
    #[serde(default)]
    error: Option<Thrown>,
    /// An error Blade raised while compiling the template.
    #[serde(default)]
    compile: Option<Compilation>,
}

#[derive(Deserialize)]
struct Compilation {
    error: Thrown,
}

#[derive(Deserialize)]
struct Thrown {
    class: String,
}

/// PHP's output for a case.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Php {
    Text {
        text: String,
    },
    /// Text that is not UTF-8, as base64.
    Bytes {
        bytes: String,
    },
    /// A result that is not a string.
    Value {
        value: Json,
    },
    /// The short name of the error's class.
    Error {
        class: String,
    },
    /// How many filter calls the compiler extension made.
    Count {
        count: usize,
    },
}

impl Php {
    fn of(group: Group, row: &Row, template: &str) -> Option<Self> {
        if let Some(error) = row
            .error
            .as_ref()
            .or_else(|| row.compile.as_ref().map(|compilation| &compilation.error))
        {
            let class = error.class.rsplit('\\').next().unwrap_or(&error.class);
            return Some(Self::Error {
                class: class.to_owned(),
            });
        }
        if let Some(bytes) = &row.bytes {
            return Some(Self::Bytes { bytes: bytes.clone() });
        }
        if let Some(value) = &row.value {
            return Some(Self::Value { value: value.clone() });
        }
        row.text.as_ref().map(|text| {
            if group == Group::Compile {
                Self::Count {
                    count: text.matches("BladeFilters::").count()
                        - template.matches("BladeFilters::").count(),
                }
            } else {
                Self::Text { text: text.clone() }
            }
        })
    }
}

/// The port's output for a case where it differs from PHP.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Port {
    Text {
        text: String,
    },
    Value {
        value: Json,
    },
    /// `phase` is the engine's error kind, `Syntax`, `Compile` or `Render`.
    Error {
        phase: String,
        #[serde(default)]
        message: Option<String>,
        variant: Option<FilterError>,
    },
    Count {
        count: usize,
    },
}

/// `conformance/fixtures/differences.json`: per group and case, PHP's output, the port's and the reason.
type Differences = BTreeMap<String, BTreeMap<String, Difference>>;

#[derive(Deserialize)]
struct Difference {
    php: Php,
    /// `null` when the port has no counterpart to run.
    rust: Option<Port>,
    #[serde(default)]
    reason: String,
}

/// The registry's errors become engine diagnostics, which retain the filter name or argument prefix.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum FilterError {
    MissingFilter,
    Argument,
}

impl FilterError {
    fn of(phase: &str, message: &str) -> Option<Self> {
        let message = message.split_once(" at ").map_or(message, |(reason, _)| reason);
        match phase {
            "Render" if message.starts_with("filter `") => Some(Self::Argument),
            "Render"
                if !message.is_empty() && message.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') =>
            {
                Some(Self::MissingFilter)
            }
            _ => None,
        }
    }
}

/// What the port produced for a case.
#[derive(Debug, PartialEq)]
enum Outcome {
    Text(String),
    Value(Json),
    Error {
        phase: String,
        message: Option<String>,
        variant: Option<FilterError>,
    },
    Count(usize),
}

impl Outcome {
    fn of(result: EngineResult<Value<'_>>) -> Self {
        match result {
            Ok(Value::Str(text)) | Ok(Value::Html(text)) => Self::Text(text.into_owned()),
            Ok(value) => Self::Value(as_json(&value)),
            Err(error) => {
                let phase = format!("{:?}", error.kind);
                let message = error.to_string();
                let variant = FilterError::of(&phase, &message);
                Self::Error {
                    phase,
                    message: Some(message),
                    variant,
                }
            }
        }
    }

    /// Whether this is PHP's own result: the same text, value or filter count, or the render error that
    /// PHP's type, argument and missing-filter errors stand for here.
    fn is(&self, php: &Php) -> bool {
        match (php, self) {
            (Php::Text { text }, Self::Text(actual)) => text == actual,
            (Php::Value { value }, Self::Value(actual)) => value == actual,
            (Php::Count { count }, Self::Count(actual)) => count == actual,
            (Php::Error { class }, Self::Error { phase, .. }) => {
                phase == "Render"
                    && (class == "MissingBladeFilterException" || ARGUMENT_ERRORS.contains(&class.as_str()))
            }
            _ => false,
        }
    }
}

fn differences() -> Differences {
    serde_json::from_str(include_str!("../../../conformance/fixtures/differences.json")).unwrap()
}

/// A value of a case file as the engine reads it. `{"$object": …}` is an object in PHP; the port reads a map.
fn value(json: &Json) -> Value<'static> {
    match json {
        Json::Null => Value::Null,
        Json::Bool(boolean) => Value::Bool(*boolean),
        Json::Number(number) => number
            .as_i64()
            .map_or_else(|| Value::Float(number.as_f64().unwrap_or(f64::NAN)), Value::Int),
        Json::String(text) => Value::string(text.clone()),
        Json::Array(items) => Value::List(items.iter().map(value).collect()),
        Json::Object(fields) => {
            if let Some(object) = fields.get("$object").filter(|inner| inner.is_object()) {
                return value(object);
            }
            Value::Map(
                fields
                    .iter()
                    .map(|(name, field)| (name.clone(), value(field)))
                    .collect(),
            )
        }
    }
}

/// A value as the fixture records PHP's results.
fn as_json(value: &Value<'_>) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(boolean) => Json::Bool(*boolean),
        Value::Int(integer) => Json::Number((*integer).into()),
        Value::Float(number) => Json::Number(serde_json::Number::from_f64(*number).unwrap()),
        Value::Str(text) | Value::Html(text) => Json::String(text.to_string()),
        Value::Json(json) => Json::clone(json),
        Value::List(items) => Json::Array(items.iter().map(as_json).collect()),
        Value::Map(fields) => Json::Object(
            fields
                .iter()
                .map(|(name, field)| (name.clone(), as_json(field)))
                .collect(),
        ),
        Value::Object(_) => Json::Null,
    }
}

/// The filter a direct case names: one of the seven built-ins.
fn builtin(name: &str) -> filters::BuiltIn {
    match name {
        "currency" => filters::currency,
        "date" => filters::date,
        "trim" => filters::trim,
        "substr" => filters::substr,
        "ucfirst" => filters::ucfirst,
        "lcfirst" => filters::lcfirst,
        "reverse" => filters::reverse,
        other => panic!("{other} is not one of the seven built-ins"),
    }
}

/// The oracle's macros, each defined the way the port registers a custom filter.
fn registered(macros: &[String]) -> Filters {
    let mut filters = Filters::new();
    for name in macros {
        let result = match name.as_str() {
            "blade-exclaim" => filters.register("exclaim", |value: &Value, args: &[Value]| {
                let suffix = match args.first() {
                    Some(suffix) => php::text(suffix)?,
                    None => "!".to_owned(),
                };
                Ok(Value::string(format!("{}{}", php::text(value)?, suffix)))
            }),
            "blade-wrap" => filters.register("wrap", |value: &Value, args: &[Value]| {
                let text = php::text(value)?;
                let argument = |position: usize, default: &str| match args.get(position) {
                    Some(argument) => php::text(argument),
                    None => Ok(default.to_owned()),
                };
                Ok(Value::string(format!(
                    "{}{text}{}",
                    argument(0, "[")?,
                    argument(1, "]")?
                )))
            }),
            "blade-slug-override" => filters.register("slug", |value: &Value, _: &[Value]| {
                Ok(Value::string(format!("macro:{}", php::text(value)?)))
            }),
            // PHP defines the macro and never runs it, because its built-in wins.
            "blade-trim-shadow" => filters.register("trim", |value: &Value, _: &[Value]| Ok(value.clone())),
            "str-shout" => filters.register("shout", |value: &Value, _: &[Value]| {
                Ok(Value::string(format!("{}!", php::text(value)?.to_uppercase())))
            }),
            other => panic!("{other} is not a macro the oracle defines"),
        };
        assert_eq!(
            result.is_err(),
            name == "blade-trim-shadow",
            "{name}: {}",
            result.map_or_else(|error| error.to_string(), |()| "registered".to_owned())
        );
    }
    filters
}

/// Renders a Rust template the way an application does, with the filters registered.
fn render(template: &str, case: &Case, defaults: &Defaults) -> Outcome {
    let mut views = MemoryLoader::new().view("page", template);
    for (name, text) in CONTEXT_VIEWS {
        views = views.view(name, text);
    }
    let mut data = ValueMap::new();
    for fields in [&defaults.data, &case.data] {
        if let Json::Object(fields) = fields {
            for (name, field) in fields {
                data.insert(name.clone(), value(field));
            }
        }
    }
    let environment = register(Environment::builder(views), Arc::new(registered(&case.macros))).build();
    Outcome::of(environment.render("page", data).map(Value::string))
}

/// The sources of the escaped echoes the engine hands to an echo transform, in order. Each is replaced by
/// `null`, so a template in the PHP dialect compiles far enough to show all of its echoes.
fn echo_sources(template: &str) -> Vec<String> {
    let mut views = MemoryLoader::new().view("page", template);
    for (name, text) in CONTEXT_VIEWS {
        views = views.view(name, text);
    }
    let sources = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&sources);
    let environment = Environment::builder(views)
        .echo_source(
            Registration::new("oxblade-filters.test.record", "1"),
            move |source: &str| -> EngineResult<Option<String>> {
                recorded.lock().unwrap().push(source.to_owned());
                Ok(Some("null".to_owned()))
            },
        )
        .build();
    let _ = environment.render("page", ValueMap::new());
    sources.lock().unwrap().clone()
}

/// The transform on its own: how many filter calls the port lowers a template's echoes to, or the error
/// that stops it.
fn lowered(template: &str) -> Outcome {
    let mut count = 0;
    for source in echo_sources(template) {
        match pipe::rewrite(&source) {
            Ok(Some(rewritten)) => count += rewritten.matches("oxblade_filters::").count(),
            Ok(None) => {}
            Err(error) => {
                return Outcome::of(Err::<Value<'_>, _>(EngineError::from(error)));
            }
        }
    }
    Outcome::Count(count)
}

/// Records a mismatch between the port and PHP, or a stale entry in `differences.json`.
fn check(
    group: Group,
    case: &Case,
    row: &Row,
    difference: Option<&Difference>,
    actual: Option<&Outcome>,
    failures: &mut Vec<String>,
) {
    let id = format!("{}#{}", group.name(), case.id);
    let Some(php) = Php::of(group, row, &case.template) else {
        if actual.is_some() {
            failures.push(format!("{id}: PHP's fixture records no output"));
        }
        return;
    };
    let Some(difference) = difference else {
        // A call without the value it filters: the port's filters take it as their first parameter.
        if actual.is_none()
            && group.is_direct()
            && matches!(&php, Php::Error { class } if class == "ArgumentCountError")
        {
            return;
        }
        match actual {
            Some(actual) if actual.is(&php) => {}
            Some(actual) => failures.push(format!(
                "{id}: the port gives {actual:?} where PHP gives {php:?}: fix the port, or add the case to \
                 conformance/fixtures/differences.json with the reason"
            )),
            None => failures.push(format!(
                "{id}: the case has no Rust template and no entry in differences.json"
            )),
        }
        return;
    };

    if difference.php != php {
        failures.push(format!(
            "{id}: PHP now gives {php:?}, where differences.json says {:?}: update the entry",
            difference.php
        ));
    }
    match (&difference.rust, actual) {
        (None, None) => {}
        (Some(port), Some(actual)) => {
            let expected = match port {
                Port::Text { text } => Outcome::Text(text.clone()),
                Port::Value { value } => Outcome::Value(value.clone()),
                Port::Error {
                    phase,
                    message,
                    variant,
                } => Outcome::Error {
                    phase: phase.clone(),
                    message: message.clone(),
                    variant: *variant,
                },
                Port::Count { count } => Outcome::Count(*count),
            };
            let same = match (&expected, actual) {
                (
                    Outcome::Error {
                        phase,
                        message,
                        variant,
                    },
                    Outcome::Error {
                        phase: actual_phase,
                        message: actual_message,
                        variant: actual_variant,
                    },
                ) => {
                    phase == actual_phase
                        && message.as_ref().is_none_or(|_| message == actual_message)
                        && variant.is_none_or(|variant| Some(variant) == *actual_variant)
                }
                _ => &expected == actual,
            };
            if !same {
                failures.push(format!(
                    "{id}: the port gives {actual:?}, where differences.json says {expected:?}"
                ));
            } else if actual.is(&php) {
                failures.push(format!(
                    "{id}: the port gives PHP's own output now: remove the entry from differences.json"
                ));
            }
        }
        (None, Some(_)) => failures.push(format!(
            "{id}: the entry says the port has no counterpart, but the case has a Rust template"
        )),
        (Some(_), None) => failures.push(format!(
            "{id}: the entry names a port output, but the case has no Rust template"
        )),
    }
}

/// The cases of a group with PHP's row and the difference entry for each.
fn walk(group: Group, actual: impl Fn(&Case, &Defaults) -> Option<Outcome>) {
    let (cases, rows) = group.files();
    let differences = differences();
    let entries = differences.get(group.name());
    let mut failures = Vec::new();
    for case in &cases.cases {
        let Some(row) = rows.get(&case.id) else {
            failures.push(format!("{}#{}: PHP's fixture has no row", group.name(), case.id));
            continue;
        };
        let difference = entries.and_then(|entries| entries.get(&case.id));
        check(
            group,
            case,
            row,
            difference,
            actual(case, &cases.defaults).as_ref(),
            &mut failures,
        );
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// A direct call, `BladeFilters::name(value, arguments…)`, which is how a template calls a filter.
fn direct(group: Group, case: &Case) -> Option<Outcome> {
    let call = case.call.as_deref()?;
    let args: Vec<Value<'_>> = case.args.iter().flatten().map(value).collect();
    let (value, arguments) = args.split_first()?;
    let result = match group {
        Group::Filters => builtin(call)(value, arguments).map_err(EngineError::from),
        _ => registered(&case.macros).apply(call, value, arguments),
    };
    Some(Outcome::of(result))
}

/// PHP's seven built-ins, called directly.
#[test]
fn filters_group() {
    walk(Group::Filters, |case, _| direct(Group::Filters, case));
}

/// Filter names resolved the way `BladeFilters::__callStatic` resolves them.
#[test]
fn resolve_group() {
    walk(Group::Resolve, |case, _| direct(Group::Resolve, case));
}

/// Every `Str` method the port offers, called through a filter name.
#[test]
fn str_group() {
    walk(Group::Str, |case, _| direct(Group::Str, case));
}

/// Templates rendered end to end: parsing, lowering, the filters, the escaping and the errors.
#[test]
fn echo_group() {
    walk(Group::Echo, |case, defaults| {
        case.rust
            .as_deref()
            .map(|template| render(template, case, defaults))
    });
}

/// The transform on its own: as many filter calls as PHP's compiler extension makes, or a named difference.
#[test]
fn compile_group() {
    walk(Group::Compile, |case, _| Some(lowered(&case.template)));
}

/// A missing filter fails the way `MissingBladeFilterException` does: at render time, naming the filter.
#[test]
fn a_missing_filter_is_a_render_error_that_names_the_filter() {
    for group in [Group::Resolve, Group::Str] {
        let (cases, rows) = group.files();
        for case in &cases.cases {
            let Some(row) = rows.get(&case.id) else {
                continue;
            };
            if Php::of(group, row, &case.template)
                == Some(Php::Error {
                    class: "MissingBladeFilterException".to_owned(),
                })
            {
                let Some(Outcome::Error { phase, message, .. }) = direct(group, case) else {
                    panic!("{}#{}: the port did not fail", group.name(), case.id)
                };
                assert_eq!(phase, "Render", "{}#{}", group.name(), case.id);
                assert_eq!(message.as_deref(), case.call.as_deref());
            }
        }
    }
}

/// Every entry in `differences.json` names a case that exists, and says why.
#[test]
fn every_difference_names_a_case() {
    for (name, entries) in differences() {
        let group = Group::ALL
            .into_iter()
            .find(|group| group.name() == name)
            .unwrap_or_else(|| panic!("differences.json has a group `{name}` that does not exist"));
        let (cases, _) = group.files();
        for (case, entry) in entries {
            assert!(
                cases.cases.iter().any(|it| it.id == case),
                "differences.json names {name}#{case}, which has no case"
            );
            assert!(!entry.reason.trim().is_empty(), "{name}#{case} has no reason");
        }
    }
}

// Inspect the same private table as the registry without exporting it from the crate.
#[allow(dead_code)]
#[path = "../src/str_filters.rs"]
mod str_filters;

mod str_methods {
    use super::str_filters::{self, NOT_FILTERS, STR_FILTERS, find};

    /// The oracle's list of the static methods of `Str` at the pinned release, with their parameters.
    const ORACLE: &str = include_str!("../../../conformance/fixtures/str-methods.json");

    fn methods() -> Vec<String> {
        let oracle: serde_json::Value = serde_json::from_str(ORACLE).unwrap();
        oracle["methods"]
            .as_array()
            .unwrap()
            .iter()
            .map(|method| method["name"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn every_str_method_is_a_filter_or_is_refused_with_a_reason() {
        let methods = methods();
        let unlisted: Vec<&String> = methods
            .iter()
            .filter(|name| find(name).is_none() && !NOT_FILTERS.iter().any(|(refused, _)| refused == name))
            .collect();
        assert!(
            unlisted.is_empty(),
            "neither a filter nor refused with a reason: {unlisted:?}"
        );

        let named = |name: &str| methods.iter().any(|method| method == name);
        for method in STR_FILTERS {
            assert!(named(method.php), "{} is not a `Str` method", method.php);
        }
        for (name, reason) in NOT_FILTERS {
            assert!(named(name), "{name} is not a `Str` method");
            assert!(!reason.is_empty(), "{name} is refused without a reason");
        }
    }

    #[test]
    fn the_typed_parameters_are_the_ones_the_oracle_lists() {
        let oracle: serde_json::Value = serde_json::from_str(ORACLE).unwrap();
        for method in oracle["methods"].as_array().unwrap() {
            let name = method["name"].as_str().unwrap();
            if find(name).is_none() {
                continue;
            }
            let first = &method["parameters"][0]["type"];
            assert_eq!(
                str_filters::typed_text(name),
                first == "string",
                "{name}: first parameter"
            );
            let ints: Vec<usize> = method["parameters"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .filter(|(_, parameter)| parameter["type"] == "int")
                .map(|(position, _)| position)
                .collect();
            assert_eq!(
                str_filters::typed_ints(name),
                ints.as_slice(),
                "{name}: int parameters"
            );
        }
    }
}
